//! OSY-26: Step-Sequencer im Klartext der Versionen (Muster, Zeilen, Drum-Kit, Muster-Clips)
//! und in der Prüfung des Projektspeichers (Samples des Drum-Kits gehören zum Projekt).

use projektstand::modell::{Klang, Muster, Schrittweite, neue_id};
use projektstand::vergleich::{Art, Bereich};
use projektstand::{Inhalt, Projekt, SampleVerweis, SpurArt, vergleiche};

fn texte(a: &[projektstand::Aenderung]) -> Vec<String> {
    a.iter().map(|x| x.to_string()).collect()
}

fn sample(datei: &str) -> SampleVerweis {
    SampleVerweis { datei: datei.into(), inhalt: Inhalt::von_bytes(datei.as_bytes()), bytes: 1 }
}

/// Spur „Drums“ mit Kit (Kick, Hat zu) und dem Muster „Beat A“ als Clip über zwei Takte.
fn projekt() -> (Projekt, String) {
    let mut p = Projekt::neu("Beat", 126.0);
    let s = p.spur_hinzufuegen("Drums", SpurArt::Midi);
    let kit = s.drumkit_mut().unwrap();
    kit.klang_setzen(Klang::neu("Kick", 36, sample("kick.wav")));
    kit.klang_setzen(Klang::neu("Hat zu", 42, sample("hat.wav")));
    let kit = kit.clone();
    let mut m = Muster::neu("Beat A");
    m.zeilen_aus_kit(&kit);
    for nr in [0, 4, 8, 12] {
        m.zeilen[0].setzen(nr, Some(110));
    }
    m.zeilen[1].setzen(2, Some(80));
    let id = m.id.clone();
    p.muster_setzen(m);
    p.muster_clip_anlegen(0, &id, 0.0, 8.0).unwrap();
    (p, id)
}

#[test]
fn klartext_muster_und_zeilen() {
    let (a, id) = projekt();
    assert!(vergleiche(&a, &a).is_empty());
    // der Satz aus dem Auftrag: ein Step mehr auf der Kick
    let mut b = a.clone();
    b.muster_mut(&id).unwrap().zeilen[0].setzen(7, Some(90));
    let v = vergleiche(&a, &b);
    assert_eq!(texte(&v), ["Muster ‚Beat A‘: ‚Kick‘ geändert (5 statt 4 Steps)"]);
    assert_eq!((v[0].art, &v[0].bereich), (Art::Geaendert, &Bereich::Projekt));
    // Step verschoben, nur der Anschlag
    let mut c = a.clone();
    c.muster_mut(&id).unwrap().zeilen[0].schieben(1, 16);
    assert_eq!(texte(&vergleiche(&a, &c)), ["Muster ‚Beat A‘: ‚Kick‘ geändert (Steps verschoben)"]);
    let mut c = a.clone();
    c.muster_mut(&id).unwrap().zeilen[1].setzen(2, Some(30));
    assert_eq!(texte(&vergleiche(&a, &c)), ["Muster ‚Beat A‘: ‚Hat zu‘ geändert (Anschlag)"]);
    // Schrittweite, Länge, Swing; der Clip selbst meldet dabei nichts (sein Loop folgt dem Muster)
    let mut c = a.clone();
    let m = c.muster_mut(&id).unwrap();
    m.schritt = Schrittweite::AchtelTriole;
    m.laenge = 9;
    m.swing = 0.4;
    c.muster_clips_abgleichen();
    assert_ne!(a.spuren[0].clips[0].schleife, c.spuren[0].clips[0].schleife);
    assert_eq!(
        texte(&vergleiche(&a, &c)),
        ["Muster ‚Beat A‘: Schrittweite 1/16 → 1/8 T", "Muster ‚Beat A‘: Länge 16 → 9 Steps", "Muster ‚Beat A‘: Swing 0 % → 40 %"]
    );
    // Stumm, Solo, Lautstärke, Ton, Name der Zeile
    let mut c = a.clone();
    let z = &mut c.muster_mut(&id).unwrap().zeilen[1];
    z.stumm = true;
    z.solo = true;
    z.lautstaerke_db = -6.0;
    z.ton = 44;
    z.name = "Hat".into();
    assert_eq!(
        texte(&vergleiche(&a, &c)),
        [
            "Muster ‚Beat A‘: Zeile ‚Hat zu‘ umbenannt in ‚Hat‘",
            "Muster ‚Beat A‘: ‚Hat‘ stummgeschaltet",
            "Muster ‚Beat A‘: Solo von ‚Hat‘ an",
            "Muster ‚Beat A‘: ‚Hat‘ spielt G#1 statt F#1",
            "Muster ‚Beat A‘: Lautstärke von ‚Hat‘ 0,0 dB → −6,0 dB",
        ]
    );
    // Zeile neu, gelöscht, umsortiert; Muster umbenannt, neu, gelöscht
    let mut c = a.clone();
    let m = c.muster_mut(&id).unwrap();
    m.zeile_hinzufuegen("Rim", 37, 6);
    m.zeilen.swap(0, 1);
    m.name = "Beat B".into();
    assert_eq!(
        texte(&vergleiche(&a, &c)),
        ["Muster ‚Beat A‘ umbenannt in ‚Beat B‘", "Muster ‚Beat B‘: Zeile ‚Rim‘ neu", "Muster ‚Beat B‘: Reihenfolge der Zeilen geändert"]
    );
    assert_eq!(texte(&vergleiche(&c, &a)), ["Muster ‚Beat B‘ umbenannt in ‚Beat A‘", "Muster ‚Beat A‘: Zeile ‚Rim‘ gelöscht", "Muster ‚Beat A‘: Reihenfolge der Zeilen geändert"]);
    let mut c = a.clone();
    c.muster_anlegen("Fill");
    let v = vergleiche(&a, &c);
    assert_eq!(texte(&v), ["Muster ‚Fill‘ neu"]);
    assert_eq!(v[0].art, Art::Neu);
    let v = vergleiche(&c, &a);
    assert_eq!((texte(&v), v[0].art), (vec!["Muster ‚Fill‘ gelöscht".to_string()], Art::Geloescht));
}

#[test]
fn klartext_muster_clips() {
    let (a, id) = projekt();
    // zweiter Clip mit demselben Muster, dann „Eigenständig machen“
    let mut b = a.clone();
    let c2 = b.muster_clip_anlegen(0, &id, 8.0, 4.0).unwrap();
    assert_eq!(texte(&vergleiche(&a, &b)), ["Clip ‚Beat A‘ auf ‚Drums‘ neu"]);
    let mut c = b.clone();
    c.muster_eigenstaendig(&c2).unwrap();
    assert_eq!(
        texte(&vergleiche(&b, &c)),
        ["Muster ‚Beat A (Kopie)‘ neu", "Clip ‚Beat A‘ auf ‚Drums‘ umbenannt in ‚Beat A (Kopie)‘", "Clip ‚Beat A (Kopie)‘ auf ‚Drums‘ spielt jetzt Muster ‚Beat A (Kopie)‘"]
    );
    // verschieben, kürzen, löschen wie jeder Clip
    let mut c = b.clone();
    c.spuren[0].clips[1].position = 16.0;
    c.spuren[0].clips[0].laenge = 4.0;
    let t = texte(&vergleiche(&b, &c));
    assert!(t.iter().any(|x| x.starts_with("Clip ‚Beat A‘ auf ‚Drums‘ verschoben")), "{t:?}");
    assert!(t.iter().any(|x| x.starts_with("Clip ‚Beat A‘ auf ‚Drums‘ gekürzt")), "{t:?}");
    assert_eq!(t.len(), 2, "{t:?}");
    let mut c = b.clone();
    c.spuren[0].clips.pop();
    assert_eq!(texte(&vergleiche(&b, &c)), ["Clip ‚Beat A‘ auf ‚Drums‘ gelöscht"]);
}

#[test]
fn klartext_drum_kit() {
    let (a, _) = projekt();
    let mut b = a.clone();
    let kit = b.spuren[0].drumkit.as_mut().unwrap();
    let k = kit.klang_mut(36).unwrap();
    k.lautstaerke_db = -3.0;
    k.pan = -0.3;
    k.halbtoene = 2.0;
    kit.klang_mut(42).unwrap().choke = 0;
    kit.klang_setzen(Klang { id: neue_id("klang"), ..Klang::neu("Clap Tight", 39, sample("clap.wav")) });
    let v = vergleiche(&a, &b);
    assert_eq!(
        texte(&v),
        [
            "Klang ‚Kick‘ auf ‚Drums‘: Lautstärke 0,0 dB → −3,0 dB",
            "Klang ‚Kick‘ auf ‚Drums‘: Pan Mitte → 30 % links",
            "Klang ‚Kick‘ auf ‚Drums‘: Tonhöhe 0 Halbtöne → +2 Halbtöne",
            "Klang ‚Hat zu‘ auf ‚Drums‘: Choke-Gruppe 1 → keine",
            "Klang ‚Clap Tight‘ im Drum-Kit von ‚Drums‘ neu (clap.wav)",
        ]
    );
    assert!(matches!(&v[0].bereich, Bereich::Spur { name, .. } if name == "Drums"));
    // Sample ersetzt (Klang auf demselben Ton von außen neu gesetzt), Klang gelöscht, Kit weg
    let mut c = b.clone();
    let kit = c.spuren[0].drumkit.as_mut().unwrap();
    let mut neu = kit.klang(36).unwrap().clone();
    neu.sample = sample("kick 808.wav");
    kit.klang_setzen(neu);
    kit.klaenge.retain(|k| k.ton != 39);
    assert_eq!(texte(&vergleiche(&b, &c)), ["Klang ‚Kick‘ auf ‚Drums‘: Sample ersetzt durch ‚kick 808.wav‘", "Klang ‚Clap Tight‘ im Drum-Kit von ‚Drums‘ gelöscht"]);
    let mut d = c.clone();
    d.spuren[0].drumkit = None;
    assert_eq!(texte(&vergleiche(&c, &d)), ["Drum-Kit auf ‚Drums‘ entfernt"]);
    let t = texte(&vergleiche(&d, &c));
    assert_eq!(t[0], "Drum-Kit auf ‚Drums‘ neu");
    assert_eq!(t.len(), 3, "Kit und seine zwei Klänge: {t:?}");
}

/// Die Samples des Drum-Kits gehören zum Projekt: Sichern verlangt sie im Projektspeicher, und
/// nach dem Neu-Öffnen ist das Projekt bytegleich wieder da.
#[test]
fn kit_samples_im_projektspeicher() {
    let tmp = std::env::temp_dir().join(format!("projektstand-muster-{}-{}", std::process::id(), neue_id("t")));
    let _ = std::fs::remove_dir_all(&tmp);
    let quelle = tmp.join("quelle");
    std::fs::create_dir_all(&quelle).unwrap();
    std::fs::write(quelle.join("kick.wav"), b"RIFF kick").unwrap();
    let mut p = Projekt::neu("Beat", 126.0);
    let s = projektstand::Projektspeicher::anlegen(&tmp.join("Projekt"), &p).unwrap();
    p.spur_hinzufuegen("Drums", SpurArt::Midi);
    // Klang mit einem Sample, das nicht im Projekt liegt: Sichern lehnt ab
    p.spuren[0].drumkit_mut().unwrap().klang_setzen(Klang::neu("Kick", 36, sample("kick.wav")));
    assert!(s.speichern(&p, None).is_err(), "Sample des Kits fehlt im Projektspeicher");
    // importiert: Sichern geht, der Verweis zeigt auf die Kopie im Projekt
    let verweis = s.sample_uebernehmen(&quelle.join("kick.wav")).unwrap();
    p.spuren[0].drumkit_mut().unwrap().klang_mut(36).unwrap().sample = verweis.clone();
    let mut m = Muster::neu("Beat A");
    m.zeile_hinzufuegen("Kick", 36, 0);
    m.zeilen[0].setzen(0, Some(127));
    let id = m.id.clone();
    p.muster_setzen(m);
    p.muster_clip_anlegen(0, &id, 0.0, 4.0).unwrap();
    s.speichern(&p, Some("mit Kit")).unwrap();
    drop(s);
    let s = projektstand::Projektspeicher::oeffnen(&tmp.join("Projekt")).unwrap();
    let q = s.arbeitsstand().unwrap();
    assert_eq!(q, p);
    assert_eq!(q.als_json(), p.als_json(), "bytegleich nach dem Neu-Öffnen");
    assert!(s.sample_pfad(&verweis).is_file(), "die Kopie des Samples liegt im Projekt");
    assert!(s.pruefen(false).unwrap().probleme.is_empty());
    let _ = std::fs::remove_dir_all(&tmp);
}
