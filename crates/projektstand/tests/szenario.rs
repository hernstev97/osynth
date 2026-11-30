//! Das ganze Szenario aus der Aufgabe, Schritt für Schritt, mit exakten Klartexten.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use projektstand::sicherung::{alle_sichern, ziel_einrichten};
use projektstand::vergleich::als_text;
use projektstand::{
    ClipInhalt, Fehler, KanalBearbeiten, PluginBearbeiten, PluginFormat, Projekt, ProjektBearbeiten,
    Projektspeicher, Speicherergebnis, SpurArt, SpurBearbeiten, vergleiche,
};

fn sample(ordner: &Path, name: &str, inhalt: &[u8]) -> std::path::PathBuf {
    fs::create_dir_all(ordner).unwrap();
    let p = ordner.join(name);
    fs::write(&p, inhalt).unwrap();
    p
}

fn texte(a: &[projektstand::Aenderung]) -> Vec<String> {
    a.iter().map(|x| x.to_string()).collect()
}

/// Ein Byte in einem (schreibgeschützten) Objekt umdrehen – wie ein Plattenfehler.
fn beschaedigen(pfad: &Path) {
    fs::set_permissions(pfad, fs::Permissions::from_mode(0o644)).unwrap();
    let mut b = fs::read(pfad).unwrap();
    let mitte = b.len() / 2;
    b[mitte] ^= 0xFF;
    fs::write(pfad, b).unwrap();
}

#[test]
fn ganzes_szenario() {
    let tmp = tempfile::tempdir().unwrap();
    let downloads = tmp.path().join("Downloads");
    let ordner = tmp.path().join("Nachtfahrt");

    // ── Projekt anlegen, Sample hinzufügen, speichern ──
    let mut p = Projekt::neu("Nachtfahrt", 120.0);
    let s = Projektspeicher::anlegen(&ordner, &p).unwrap();
    let kick_datei = sample(&downloads, "kick.wav", b"RIFF....kick-version-1....");
    let kick = s.sample_uebernehmen(&kick_datei).unwrap();
    assert_eq!(kick.datei, "kick.wav");

    let drums = p.spur_hinzufuegen("Drums", SpurArt::Audio);
    drums.kanal.lautstaerke_db = -6.0;
    drums.audioclip_hinzufuegen(kick.clone(), 0.0, 16.0);
    let z = s.zustand_ablegen(b"serum-preset-A").unwrap();
    let synth = p.spur_hinzufuegen("Synth", SpurArt::Midi);
    let serum = synth.kanal.plugin_hinzufuegen(PluginFormat::Vst3, "~/.vst3/Serum2.vst3", "serum2-vst3-id", "Serum 2");
    serum.parameter_setzen("Cutoff", 0.40);
    serum.zustand = Some(z.clone());
    p.spur_hinzufuegen("Pad", SpurArt::Midi);
    p.spur_hinzufuegen("Vocals", SpurArt::Audio);

    assert_eq!(
        s.speichern(&p, None).unwrap(),
        Speicherergebnis::NeueVersion(1)
    );
    // Speichern ohne Änderung legt keine leere Version an
    assert_eq!(
        s.speichern(&p, None).unwrap(),
        Speicherergebnis::Unveraendert(Some(1))
    );
    assert_eq!(s.alle_versionen().unwrap().len(), 1);
    // projekt.json ist lesbares JSON
    let json = fs::read_to_string(s.projektdatei()).unwrap();
    assert!(json.contains("\"name\": \"Drums\""));
    assert!(json.contains("\"format\": \"VST3\""));

    // ── Parameter ändern, Spur hinzufügen, speichern ──
    p.tempo = 128.0;
    p.spur_nach_name_mut("Drums").unwrap().kanal.lautstaerke_db = -3.5;
    let lead = p.spur_nach_name_mut("Synth").unwrap();
    lead.name = "Lead".into();
    lead.kanal
        .plugin_nach_name_mut("Serum 2")
        .unwrap()
        .parameter_setzen("Cutoff", 0.62);
    p.spur_nach_name_mut("Vocals").unwrap().kanal.plugin_hinzufuegen(
        PluginFormat::Clap,
        "",
        "com.fabfilter.pro-q.4",
        "Pro-Q 4",
    );
    p.spur_hinzufuegen("Bass", SpurArt::Audio);
    assert_eq!(
        s.speichern(&p, None).unwrap(),
        Speicherergebnis::NeueVersion(2)
    );

    // ── Diff prüfen (exakter Klartext) ──
    assert_eq!(
        texte(&s.vergleichen(1, 2).unwrap()),
        [
            "Tempo 120 → 128",
            "Lautstärke ‚Drums‘ −6,0 dB → −3,5 dB",
            "Spur ‚Synth‘ umbenannt in ‚Lead‘",
            "Serum 2 auf ‚Lead‘: Parameter ‚Cutoff‘ 0,40 → 0,62",
            "Plugin ‚Pro-Q 4‘ auf ‚Vocals‘ hinzugefügt",
            "Spur ‚Bass‘ neu",
        ]
    );

    // ── Sample ersetzen, Spur löschen, benannte Version ──
    let kick2 = s
        .sample_uebernehmen(&sample(
            &tmp.path().join("Neu"),
            "kick.wav",
            b"RIFF....kick-version-2....",
        ))
        .unwrap();
    match &mut p.spur_nach_name_mut("Drums").unwrap().clips[0].inhalt {
        ClipInhalt::Audio(a) => a.sample = kick2,
        ClipInhalt::Midi(_) | ClipInhalt::Muster(_) => unreachable!(),
    }
    p.spur_entfernen("Pad");
    assert_eq!(
        s.speichern(&p, Some("Mixdown 1")).unwrap(),
        Speicherergebnis::NeueVersion(3)
    );
    assert_eq!(
        texte(&s.vergleichen(2, 3).unwrap()),
        [
            "Sample ‚kick.wav‘ auf ‚Drums‘ ersetzt",
            "Spur ‚Pad‘ gelöscht"
        ]
    );
    assert_eq!(s.version(3).unwrap().name.as_deref(), Some("Mixdown 1"));

    // ── Alte Version wiederherstellen (nicht-destruktiv) ──
    assert_eq!(
        s.wiederherstellen(1).unwrap(),
        Speicherergebnis::NeueVersion(4)
    );
    assert_eq!(s.arbeitsstand().unwrap(), s.version_laden(1).unwrap());
    assert!(vergleiche(&s.version_laden(1).unwrap(), &s.version_laden(4).unwrap()).is_empty());
    let zeitleiste: Vec<u32> = s
        .zeitleiste("Original")
        .unwrap()
        .iter()
        .map(|v| v.nummer)
        .collect();
    assert_eq!(zeitleiste, [4, 3, 2, 1], "nichts geht verloren");
    assert_eq!(
        s.version(4).unwrap().notiz.as_deref(),
        Some("wiederhergestellt aus Version 1")
    );
    // nochmal dasselbe wiederherstellen ändert nichts
    assert_eq!(
        s.wiederherstellen(1).unwrap(),
        Speicherergebnis::Unveraendert(Some(4))
    );

    // ── Variante anlegen und wechseln ──
    let mut remix = s.variante_anlegen("Remix-Idee", Some(2)).unwrap();
    assert_eq!(remix, s.version_laden(2).unwrap());
    assert_eq!(s.aktive_variante().unwrap().name, "Remix-Idee");
    remix.tempo = 140.0;
    remix.spur_nach_name_mut("Drums").unwrap().kanal.stumm = true;
    assert_eq!(
        s.speichern(&remix, None).unwrap(),
        Speicherergebnis::NeueVersion(5)
    );
    let zl: Vec<u32> = s
        .zeitleiste("Remix-Idee")
        .unwrap()
        .iter()
        .map(|v| v.nummer)
        .collect();
    assert_eq!(zl, [5, 2, 1]);
    assert_eq!(
        texte(&s.vergleichen(2, 5).unwrap()),
        ["Tempo 128 → 140", "Spur ‚Drums‘ stummgeschaltet"]
    );

    let original = s.variante_wechseln("Original").unwrap();
    assert_eq!(original, s.version_laden(4).unwrap());
    assert_eq!(s.arbeitsstand().unwrap(), original);
    let wieder = s.variante_wechseln("Remix-Idee").unwrap();
    assert_eq!(wieder.tempo, 140.0);
    s.variante_wechseln("Original").unwrap();
    assert!(matches!(
        s.variante_anlegen("Remix-Idee", None),
        Err(Fehler::VarianteExistiert(_))
    ));

    // ── Einzelne Spur aus alter Version zurückholen ──
    let gefunden: Vec<u32> = s
        .spur_suchen("pad")
        .unwrap()
        .iter()
        .map(|v| v.nummer)
        .collect();
    assert_eq!(
        gefunden,
        [1, 2, 4, 5],
        "Version 5 ist die Remix-Idee (von Version 2)"
    );
    s.variante_wechseln("Original").unwrap();
    // aktueller Stand = Version 4 (= Version 1); Spur „Lead“ aus Version 2 zurückholen:
    // gleiche ID wie „Synth“ ⇒ wird ersetzt, nicht verdoppelt.
    assert_eq!(
        s.spur_zurueckholen(2, "Lead").unwrap(),
        Speicherergebnis::NeueVersion(6)
    );
    let jetzt = s.arbeitsstand().unwrap();
    assert_eq!(jetzt.spuren.len(), 4);
    assert_eq!(
        texte(&s.vergleichen(4, 6).unwrap()),
        [
            "Spur ‚Synth‘ umbenannt in ‚Lead‘",
            "Serum 2 auf ‚Lead‘: Parameter ‚Cutoff‘ 0,40 → 0,62",
        ]
    );
    assert!(matches!(
        s.spur_zurueckholen(3, "Pad"),
        Err(Fehler::SpurFehlt { version: 3, .. })
    ));

    // ── Original-Sample löschen, Projekt trotzdem vollständig ──
    fs::remove_dir_all(&downloads).unwrap();
    fs::remove_dir_all(tmp.path().join("Neu")).unwrap();
    let bericht = s.pruefen(true).unwrap();
    assert!(bericht.alles_gesichert(), "{bericht}");
    assert_eq!(bericht.versionen, 6);
    assert_eq!(bericht.varianten, 2);
    assert_eq!(bericht.samples, 2);
    assert_eq!(bericht.zustaende, 1);
    assert!(bericht.to_string().starts_with("Alles gesichert ✓\n"));
    assert_eq!(
        fs::read(s.sample_pfad(&kick)).unwrap(),
        b"RIFF....kick-version-1...."
    );
    assert_eq!(s.zustand_laden(&z).unwrap(), b"serum-preset-A");

    // ── Sicherung spiegeln und prüfen ──
    let platte = tmp.path().join("Sicherungsplatte");
    fs::create_dir(&platte).unwrap();
    // ohne Marke: „nicht angeschlossen“, nichts wird geschrieben
    assert!(matches!(
        s.sichern(&platte, true),
        Err(Fehler::KeinSicherungsziel(_))
    ));
    assert_eq!(fs::read_dir(&platte).unwrap().count(), 0);
    ziel_einrichten(&platte).unwrap();
    let b1 = s.sichern(&platte, true).unwrap();
    assert!(b1.erfolgreich(), "{b1}");
    assert!(b1.neue_objekte > 0);
    assert_eq!(b1.neue_versionseintraege, 6);
    let b2 = s.sichern(&platte, false).unwrap();
    assert!(b2.erfolgreich());
    assert_eq!(b2.neue_objekte, 0, "inkrementell: nichts doppelt kopiert");
    assert_eq!(b2.schon_da, b1.neue_objekte);
    let sicherung = Projektspeicher::oeffnen(&platte.join("Nachtfahrt")).unwrap();
    assert!(sicherung.pruefen(true).unwrap().alles_gesichert());
    assert_eq!(sicherung.arbeitsstand().unwrap(), s.arbeitsstand().unwrap());
    assert_eq!(
        sicherung.vergleichen(1, 2).unwrap(),
        s.vergleichen(1, 2).unwrap()
    );
    assert!(s.sicherungsstatus().starts_with("Gesichert ✓"));
    // keine Reste in tmp/
    assert_eq!(
        fs::read_dir(sicherung.ordner().join("verlauf/tmp"))
            .unwrap()
            .count(),
        0
    );

    // ── Beschädigtes Objekt wird erkannt ──
    beschaedigen(&s.sample_pfad(&kick));
    let bericht = s.pruefen(true).unwrap();
    assert!(!bericht.alles_gesichert());
    assert_eq!(
        bericht
            .probleme
            .iter()
            .map(|p| p.to_string())
            .collect::<Vec<_>>(),
        ["Sample ‚kick.wav‘ ist beschädigt – betrifft Versionen 1–2, 4–6 und den aktuellen Stand"]
    );
    assert!(
        bericht
            .to_string()
            .starts_with("Achtung: 1 Problem gefunden ✗\n")
    );
    // Laden des kaputten Inhalts schlägt fehl statt still falsche Daten zu liefern
    assert!(matches!(
        s.lager().lesen(&kick.inhalt),
        Err(Fehler::Beschaedigt(_))
    ));
    // Kaputtes wird nicht in die Sicherung übertragen, die gute Kopie bleibt
    let b3 = s.sichern(&platte, true).unwrap();
    assert!(b3.pruefung.alles_gesichert());
    assert!(sicherung.pruefen(true).unwrap().alles_gesichert());
    // … und repariert
    let r = s.reparieren(&sicherung).unwrap();
    assert_eq!(r.repariert, ["Sample ‚kick.wav‘"]);
    assert!(s.pruefen(true).unwrap().alles_gesichert());
}

#[test]
fn gleiche_datei_wird_nur_einmal_gespeichert() {
    let tmp = tempfile::tempdir().unwrap();
    let s = Projektspeicher::anlegen(&tmp.path().join("P"), &Projekt::neu("P", 120.0)).unwrap();
    let a = sample(tmp.path(), "a.wav", &vec![7u8; 100_000]);
    let b = sample(&tmp.path().join("anderswo"), "b.wav", &vec![7u8; 100_000]);
    let (va, neu_a) = s.sample_uebernehmen_mit_info(&a).unwrap();
    let (vb, neu_b) = s.sample_uebernehmen_mit_info(&b).unwrap();
    let (_, neu_a2) = s.sample_uebernehmen_mit_info(&a).unwrap();
    assert!(neu_a && !neu_b && !neu_a2);
    assert_eq!(va.inhalt, vb.inhalt);
    assert_eq!(s.lager().alle().unwrap().len(), 1);
    // gleicher Plugin-Zustand: auch nur einmal
    let z1 = s.zustand_ablegen(b"zustand").unwrap();
    let z2 = s.zustand_ablegen(b"zustand").unwrap();
    assert_eq!(z1, z2);
    assert_eq!(s.lager().alle().unwrap().len(), 2);
}

#[test]
fn vergleich_kennt_alle_aenderungsarten() {
    let mut a = Projekt::neu("Song", 120.0);
    let st = projektstand::Inhalt::von_bytes(b"x");
    let probe = SampleVerweisFabrik::neu("snare.wav");
    let spur = a.spur_hinzufuegen("Drums", SpurArt::Audio);
    spur.audioclip_hinzufuegen(probe, 0.0, 16.0);
    let eq = spur.kanal.plugin_hinzufuegen(PluginFormat::Clap, "", "eq", "Pro-Q 4");
    eq.parameter_setzen("Gain", 0.5);
    spur.kanal.plugin_hinzufuegen(PluginFormat::Clap, "", "comp", "Pro-C 3");
    a.spur_hinzufuegen("Pad", SpurArt::Midi);

    let mut b = a.clone();
    b.titel = "Song (neu)".into();
    let d = b.spur_nach_name_mut("Drums").unwrap();
    d.kanal.pan = 0.3;
    d.kanal.stumm = true;
    d.clips[0].position = 16.0;
    d.clips[0].laenge = 32.0;
    d.kanal.geraete.swap(0, 1);
    let eq = d.kanal.plugin_nach_name_mut("Pro-Q 4").unwrap();
    eq.umgangen = true;
    eq.zustand = Some(st);
    eq.parameter_setzen("Q", 0.7);
    eq.parameter.retain(|p| p.name != "Gain");
    b.spuren.swap(0, 1);

    assert_eq!(
        texte(&vergleiche(&a, &b)),
        [
            "Projekttitel ‚Song‘ → ‚Song (neu)‘",
            "Pan ‚Drums‘ Mitte → 30 % rechts",
            "Spur ‚Drums‘ stummgeschaltet",
            "Plugin ‚Pro-Q 4‘ auf ‚Drums‘ umgangen (Bypass)",
            "Pro-Q 4 auf ‚Drums‘: Parameter ‚Q‘ neu (0,70)",
            "Pro-Q 4 auf ‚Drums‘: Parameter ‚Gain‘ entfällt",
            "Pro-Q 4 auf ‚Drums‘: interner Zustand geändert (Preset, Wavetable o. Ä.)",
            "Reihenfolge der Plugins auf ‚Drums‘ geändert",
            "Clip ‚snare‘ auf ‚Drums‘ verschoben: Takt 1 → 5",
            "Clip ‚snare‘ auf ‚Drums‘ verlängert: 4 → 8 Takte",
            "Spur ‚Drums‘ nach unten verschoben",
        ]
    );
    assert_eq!(als_text(&vergleiche(&a, &a)), "Keine Unterschiede");
}

struct SampleVerweisFabrik;
impl SampleVerweisFabrik {
    fn neu(datei: &str) -> projektstand::SampleVerweis {
        projektstand::SampleVerweis {
            datei: datei.into(),
            inhalt: projektstand::Inhalt::von_bytes(datei.as_bytes()),
            bytes: 1,
        }
    }
}

#[test]
fn speichern_verweigert_fremde_samples() {
    let tmp = tempfile::tempdir().unwrap();
    let s = Projektspeicher::anlegen(&tmp.path().join("P"), &Projekt::neu("P", 120.0)).unwrap();
    let mut p = s.arbeitsstand().unwrap();
    p.spur_hinzufuegen("Drums", SpurArt::Audio)
        .audioclip_hinzufuegen(SampleVerweisFabrik::neu("fremd.wav"), 0.0, 4.0);
    assert!(
        matches!(s.speichern(&p, None), Err(Fehler::SampleNichtAbgelegt(n)) if n == "fremd.wav")
    );
    assert!(s.alle_versionen().unwrap().is_empty());
}

#[test]
fn name_nachtraeglich_und_ungespeicherte_aenderungen() {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = Projekt::neu("P", 120.0);
    let s = Projektspeicher::anlegen(&tmp.path().join("P"), &p).unwrap();
    p.spur_hinzufuegen("Drums", SpurArt::Audio);
    assert_eq!(
        s.speichern(&p, None).unwrap(),
        Speicherergebnis::NeueVersion(1)
    );
    // ohne Änderung, aber mit Name: die letzte Version bekommt den Namen
    assert_eq!(
        s.speichern(&p, Some("Mixdown 1")).unwrap(),
        Speicherergebnis::Benannt(1)
    );
    assert_eq!(s.version(1).unwrap().name.as_deref(), Some("Mixdown 1"));

    // Änderung nur in projekt.json (z. B. Zwischenspeichern der DAW / von Hand)
    p.tempo = 90.0;
    s.arbeitsstand_schreiben(&p).unwrap();
    assert_eq!(
        texte(&s.ungesicherte_aenderungen().unwrap()),
        ["Tempo 120 → 90"]
    );
    // Variante anlegen sichert das vorher automatisch – nichts geht verloren
    s.variante_anlegen("Langsam?", Some(1)).unwrap();
    let v2 = s.version(2).unwrap();
    assert_eq!(v2.variante, "Original");
    assert!(v2.notiz.unwrap().starts_with("automatisch gesichert vor"));
    assert_eq!(s.version_laden(2).unwrap().tempo, 90.0);
    assert_eq!(s.arbeitsstand().unwrap().tempo, 120.0);
}

#[test]
fn absturz_beim_speichern_hinterlaesst_keinen_schaden() {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = Projekt::neu("P", 120.0);
    let s = Projektspeicher::anlegen(&tmp.path().join("P"), &p).unwrap();
    p.spur_hinzufuegen("Drums", SpurArt::Audio);
    s.speichern(&p, None).unwrap();

    // Simulierter Absturz: halbe Zwischendatei in tmp/ und ein Versionseintrag,
    // auf den varianten.json noch nicht zeigt.
    fs::write(s.ordner().join("verlauf/tmp/123-abgebrochen.tmp"), b"halb").unwrap();
    let mut v = s.version(1).unwrap();
    v.nummer = 2;
    v.vorgaenger = Some(1);
    fs::write(
        s.ordner().join("verlauf/versionen/000002.json"),
        serde_json::to_vec_pretty(&v).unwrap(),
    )
    .unwrap();

    let b = s.pruefen(true).unwrap();
    assert!(b.alles_gesichert(), "{b}");
    assert_eq!(b.versionen, 1);
    assert_eq!(
        b.hinweise,
        [
            "Version 2 wurde nie fertig gespeichert (vermutlich Absturz beim Speichern) – harmlos, wird ignoriert"
        ]
    );
    // Nächstes Speichern überspringt die Nummer, nichts wird überschrieben
    p.tempo = 125.0;
    assert_eq!(
        s.speichern(&p, None).unwrap(),
        Speicherergebnis::NeueVersion(3)
    );
    assert_eq!(s.version(3).unwrap().vorgaenger, Some(1));
}

#[test]
fn fehlende_teile_und_alle_sichern() {
    let tmp = tempfile::tempdir().unwrap();
    let projekte = tmp.path().join("Projekte");
    let mut p = Projekt::neu("A", 120.0);
    let a = Projektspeicher::anlegen(&projekte.join("A"), &p).unwrap();
    let v = a
        .sample_uebernehmen(&sample(tmp.path(), "loop.wav", b"loop"))
        .unwrap();
    p.spur_hinzufuegen("Loop", SpurArt::Audio)
        .audioclip_hinzufuegen(v.clone(), 0.0, 4.0);
    a.speichern(&p, None).unwrap();
    let b = Projektspeicher::anlegen(&projekte.join("B"), &Projekt::neu("B", 90.0)).unwrap();
    b.speichern(&b.arbeitsstand().unwrap(), None).unwrap();
    fs::create_dir(projekte.join("kein-projekt")).unwrap();

    let platte = tmp.path().join("Platte");
    fs::create_dir(&platte).unwrap();
    assert!(matches!(
        alle_sichern(&projekte, &platte),
        Err(Fehler::KeinSicherungsziel(_))
    ));
    ziel_einrichten(&platte).unwrap();
    let ergebnisse = alle_sichern(&projekte, &platte).unwrap();
    assert_eq!(ergebnisse.len(), 2);
    assert!(
        ergebnisse
            .iter()
            .all(|(_, r)| r.as_ref().unwrap().erfolgreich())
    );

    // Sample geht im Projekt verloren → Prüfung meldet es mit Namen und Versionen
    let pfad = a.sample_pfad(&v);
    fs::remove_file(&pfad).unwrap();
    let bericht = a.pruefen(false).unwrap();
    assert_eq!(
        bericht
            .probleme
            .iter()
            .map(|p| p.to_string())
            .collect::<Vec<_>>(),
        ["Sample ‚loop.wav‘ fehlt – betrifft Version 1 und den aktuellen Stand"]
    );
    let r = a
        .reparieren(&Projektspeicher::oeffnen(&platte.join("A")).unwrap())
        .unwrap();
    assert_eq!(r.repariert.len(), 1);
    assert_eq!(fs::read(&pfad).unwrap(), b"loop");
}

#[test]
fn beschaedigtes_wird_nicht_gesichert() {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = Projekt::neu("P", 120.0);
    let s = Projektspeicher::anlegen(&tmp.path().join("P"), &p).unwrap();
    let v = s
        .sample_uebernehmen(&sample(tmp.path(), "hat.wav", &vec![3u8; 5000]))
        .unwrap();
    p.spur_hinzufuegen("Hats", SpurArt::Audio)
        .audioclip_hinzufuegen(v.clone(), 0.0, 4.0);
    s.speichern(&p, None).unwrap();
    beschaedigen(&s.sample_pfad(&v));

    let platte = tmp.path().join("Platte");
    fs::create_dir(&platte).unwrap();
    ziel_einrichten(&platte).unwrap();
    let b = s.sichern(&platte, true).unwrap();
    assert!(!b.erfolgreich());
    assert_eq!(b.probleme.len(), 1, "{b}");
    assert!(b.to_string().starts_with("Sicherung unvollständig ✗"));
    // die Sicherung enthält das kaputte Sample nicht – und sagt das auch
    let ziel = Projektspeicher::oeffnen(&platte.join("P")).unwrap();
    assert!(!ziel.lager().hat(&v.inhalt));
    assert_eq!(
        ziel.pruefen(true)
            .unwrap()
            .probleme
            .iter()
            .map(|p| p.to_string())
            .collect::<Vec<_>>(),
        ["Sample ‚hat.wav‘ fehlt – betrifft Version 1 und den aktuellen Stand"]
    );
    assert!(!s.sicherungsstatus().starts_with("Gesichert ✓"));
}
