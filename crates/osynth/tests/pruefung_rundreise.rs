//! Prüfdurchgang 1.12.2026 (Auftrag 0280): Sichern, Schließen, Neu-Öffnen, alte Version
//! wiederherstellen, Autosicherung und Wiederherstellen nach einem Absturz, alles durch die
//! echte App (Strg+S, Strg+Q, Versionsmenü, Frage „Wiederherstellen?“) und mit einem Projekt,
//! in dem alle neuen Funktionen zugleich stecken (siehe `pruefhilfe::reich`).
//!
//! Geprüft wird jedes Mal: Das Projekt steht Wert für Wert so da wie vorher, die Datei ist
//! bytegleich, und der WAV-Export klingt Sample für Sample gleich. Engine ohne Audio-Gerät,
//! nie hörbar.
mod pruefhilfe;
use eframe::egui::{Key, Modifiers};
use osynth_modell::*;
use pruefhilfe::*;

/// Was sich zwischen zwei Projekten unterscheidet, in Worten (für die Fehlermeldung).
fn unterschied(a: &Projekt, b: &Projekt) -> String {
    let (ja, jb) = (a.als_json(), b.als_json());
    let zeilen: Vec<String> = ja.lines().zip(jb.lines()).filter(|(x, y)| x != y).take(8).map(|(x, y)| format!("- {}\n+ {}", x.trim(), y.trim())).collect();
    format!("{} gegen {} Zeilen\n{}", ja.lines().count(), jb.lines().count(), zeilen.join("\n"))
}

fn gleich(ist: &Projekt, soll: &Projekt, wo: &str) {
    assert!(ist == soll, "{wo}: das Projekt hat sich verändert\n{}", unterschied(soll, ist));
    assert_eq!(ist.als_json(), soll.als_json(), "{wo}: die Projektdatei ist nicht bytegleich");
}

#[test]
fn alles_ueberlebt_sichern_schliessen_oeffnen_und_alte_versionen() {
    let so = testplugin();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let r = reich(&mut a, Some(&so));
    a.sichern();
    let v1 = a.app().sitzung().aktuelle_version().expect("v1").nummer;
    let stand1 = a.projekt().clone();
    assert!(stand1.spuren[0].clips.iter().any(|c| stand1.drummer_clip(c)), "ein Drummer-Clip ist im Projekt");
    let ton1 = a.export("v1.wav", 0.0, 24.0);
    assert!(spitze(&ton1) > 0.05, "das Projekt klingt (Spitze {})", spitze(&ton1));

    // Schließen und neu starten
    let wurzel = a.beenden();
    let mut a = starten(&wurzel);
    assert!(a.app().sitzung().wiederherstellbar().is_none(), "nach sauberem Beenden keine Wiederherstellen-Frage");
    gleich(a.projekt(), &stand1, "nach dem Neustart");
    assert!(!a.app().sitzung().ungespeichert());
    assert_eq!(a.app().sitzung().versionen().len(), 1, "Beenden ohne Änderung legt keine Version an");
    assert!(a.export("v1-neu.wav", 0.0, 24.0) == ton1, "Export nach dem Neustart klingt anders");

    // Ändern, was neu ist, und als v2 sichern
    a.taste(Key::K, Modifiers::NONE);
    let (bass, eq, muster) = (r.bass.clone(), r.eq.clone(), r.muster.clone());
    a.h.state_mut().einstellen(move |p, _, _| {
        p.tempo_punkte.push(TempoPunkt { schlag: 16.0, bpm: 133.3, rampe: true });
        p.taktart_setzen(2, Taktart { zaehler: 5, nenner: 4 });
        p.varispeed.modus = VarispeedModus::BandUndMidi;
        let k = &mut p.spur_mut(&bass).unwrap().kanal;
        k.automation.kurve_oder_neu(&AutomationsZiel::Lautstaerke).einfuegen(Punkt::neu(6.5, 0.61234567));
        k.geraete.iter_mut().find(|g| g.id == eq).unwrap().eigen.as_mut().unwrap().setzen(eq_param::band(1, eq_param::GAIN), 9.0);
        k.geraete[0].sidechain.clear();
        let m = p.muster_mut(&muster).unwrap();
        m.zeilen[0].setzen(5, Some(99));
        m.swing = 0.0;
        if let ClipInhalt::Midi(c) = &mut p.spuren[2].clips[0].inhalt {
            c.regler_spur_mut(ReglerArt::Pitchbend).einfuegen(5.0, 12000);
        }
    });
    a.schritte(4);
    a.sichern();
    let v2 = a.app().sitzung().aktuelle_version().unwrap().nummer;
    assert!(v2 > v1);
    let stand2 = a.projekt().clone();
    assert!(stand2 != stand1);
    let ton2 = a.export("v2.wav", 0.0, 24.0);
    assert!(ton2 != ton1, "die Änderungen sind zu hören");

    // v1 über das Versionsmenü wiederherstellen: alles von damals steht wieder da
    a.version_wiederherstellen(v1);
    gleich(a.projekt(), &stand1, "v1 wiederhergestellt");
    assert!(!a.app().sitzung().ungespeichert());
    assert!(a.export("v1-zurueck.wav", 0.0, 24.0) == ton1, "wiederhergestellte v1 klingt anders als damals");
    // Rückgängig hat danach nichts mehr, und die App läuft weiter (Wiedergabe, Editor)
    a.taste(Key::Z, STRG);
    gleich(a.projekt(), &stand1, "Strg+Z nach dem Wiederherstellen");
    a.taste(Key::Space, Modifiers::NONE);
    a.warten(0.4);
    assert!(a.app().status().spielt);
    a.taste(Key::Space, Modifiers::NONE);
    a.warten(0.2);

    // und wieder v2: die neuere Version ist nicht verloren
    a.version_wiederherstellen(v2);
    gleich(a.projekt(), &stand2, "v2 wiederhergestellt");
    assert!(a.export("v2-zurueck.wav", 0.0, 24.0) == ton2, "wiederhergestellte v2 klingt anders als damals");

    // Neustart mit dem wiederhergestellten Stand
    let wurzel = a.beenden();
    let a = starten(&wurzel);
    gleich(a.projekt(), &stand2, "Neustart nach dem Wiederherstellen");
    assert!(a.app().sitzung().wiederherstellbar().is_none());
}

#[test]
fn autosicherung_und_absturz_bringen_alles_zurueck() {
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    a.taste(Key::K, Modifiers::NONE);
    a.sichern();
    let leer = a.projekt().clone();
    // alles Neue kommt ungesichert dazu, die Autosicherung schreibt es, dann der Absturz
    reich(&mut a, None);
    let voll = a.projekt().clone();
    assert!(a.app().sitzung().ungespeichert());
    a.h.state_mut().sitzung_mut().autosicherung_faellig_machen();
    a.schritte(6);
    let ton = a.export("vor-absturz.wav", 0.0, 24.0);
    let wurzel = a.absturz();

    // Neustart: Frage, die letzte Version ist geladen
    let mut a = starten(&wurzel);
    let w = a.app().sitzung().wiederherstellbar().expect("nach dem Absturz fragt OSYNTH nach dem automatisch gesicherten Stand");
    assert!(!w.aenderungen.is_empty());
    gleich(a.projekt(), &leer, "vor der Antwort gilt die letzte Version");
    // solange die Frage offen ist, wirkt kein Kürzel
    a.taste(Key::K, Modifiers::NONE);
    gleich(a.projekt(), &leer, "K bei offener Frage");
    a.klick_auf("Wiederherstellen");
    a.schritte(6);
    assert!(a.app().sitzung().wiederherstellbar().is_none());
    gleich(a.projekt(), &voll, "nach „Wiederherstellen“");
    assert!(a.app().sitzung().ungespeichert(), "der wiederhergestellte Stand ist noch keine Version");
    assert!(a.export("nach-absturz.wav", 0.0, 24.0) == ton, "nach dem Wiederherstellen klingt der Export anders");
    // sichern, neu starten: jetzt ohne Frage
    a.sichern();
    let wurzel = a.beenden();
    let mut a = starten(&wurzel);
    assert!(a.app().sitzung().wiederherstellbar().is_none());
    gleich(a.projekt(), &voll, "Neustart nach dem Sichern");

    // zweiter Absturz, diesmal „Letzte Version“: der automatische Stand ist weg, nichts sonst
    a.taste(Key::K, Modifiers::NONE);
    a.h.state_mut().einstellen(|p, _, _| p.tempo_punkte.clear());
    a.schritte(2);
    a.h.state_mut().sitzung_mut().autosicherung_faellig_machen();
    a.schritte(6);
    let wurzel = a.absturz();
    let mut a = starten(&wurzel);
    assert!(a.app().sitzung().wiederherstellbar().is_some());
    a.klick_auf("Letzte Version");
    a.schritte(6);
    gleich(a.projekt(), &voll, "nach „Letzte Version“");
    assert!(!a.app().sitzung().ungespeichert());
    let wurzel = a.beenden();
    let a = starten(&wurzel);
    assert!(a.app().sitzung().wiederherstellbar().is_none(), "die verworfene Autosicherung kommt nicht wieder");
    gleich(a.projekt(), &voll, "Neustart nach „Letzte Version“");
}
