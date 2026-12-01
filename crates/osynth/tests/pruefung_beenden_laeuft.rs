//! Prüfdurchgang 1.12.2026 (Auftrag 0280): Beenden, während etwas läuft. Strg+Q (und Fenster
//! schließen, Abmelden) sichert still. Läuft dabei eine Aufnahme oder schreibt die Automation
//! gerade einen Durchgang, muss OSYNTH erst stoppen wie bei der Leertaste: Die Aufnahme landet
//! als Clip im Projekt, der Write-Durchgang wird abgeschlossen und der Kanal steht danach auf
//! Touch. Echte App, Engine ohne Audio-Gerät (nimmt Stille auf), nie hörbar.
mod pruefhilfe;
use eframe::egui::{Key, Modifiers};
use osynth_modell::*;
use pruefhilfe::*;

#[test]
fn beenden_waehrend_der_aufnahme_behaelt_die_aufnahme() {
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    a.spur("Audiospur");
    a.h.state_mut().einstellen(|p, _, _| {
        p.spuren[0].aufnahme = true;
        p.metronom.einzaehler_takte = 0;
    });
    a.sichern();
    a.taste(Key::R, Modifiers::NONE);
    a.bis(5.0, "Aufnahme läuft", |x| x.status().nimmt_auf);
    a.warten(0.8);
    let wurzel = a.beenden();
    let a = starten(&wurzel);
    assert!(a.app().sitzung().wiederherstellbar().is_none());
    let spur = &a.projekt().spuren[0];
    assert_eq!(spur.clips.len(), 1, "die Aufnahme, die beim Beenden lief, fehlt im Projekt");
    let ClipInhalt::Audio(clip) = &spur.clips[0].inhalt else { panic!("Audioclip erwartet") };
    assert!(spur.clips[0].laenge > 0.5, "Länge {}", spur.clips[0].laenge);
    assert!(a.app().sitzung().sample_pfad(&clip.sample).exists(), "die Aufnahme liegt im Projekt");
    let roh: Vec<_> = std::fs::read_dir(wurzel.join("Projekt").join(osynth::app::AUFNAHMEN)).map(|d| d.flatten().collect()).unwrap_or_default();
    assert!(roh.is_empty(), "Rohdateien bleiben im Aufnahmeordner liegen: {roh:?}");
}

#[test]
fn beenden_im_write_durchgang_schliesst_ihn_ab() {
    // Bezug: derselbe Durchgang, mit der Leertaste gestoppt
    let durchgang = |beenden: bool| -> Projekt {
        let tmp = tempfile::tempdir().unwrap();
        let mut a = starten(tmp.path());
        a.spur("Audiospur");
        a.h.state_mut().einstellen(|p, _, _| {
            let k = &mut p.spuren[0].kanal;
            k.lautstaerke_db = -6.0;
            k.automation.modus = AutomationsModus::Write;
            k.automation.kurve_oder_neu(&AutomationsZiel::Lautstaerke).punkte = (0..40).map(|i| Punkt::neu(i as f64 * 0.25, 0.2 + 0.01 * i as f64)).collect();
        });
        a.sichern();
        a.taste(Key::Space, Modifiers::NONE);
        a.bis(5.0, "Wiedergabe läuft", |x| x.status().spielt);
        a.warten(0.8);
        if !beenden {
            a.taste(Key::Space, Modifiers::NONE);
            a.warten(0.3);
            return a.projekt().clone();
        }
        let wurzel = a.beenden();
        let a = starten(&wurzel);
        assert!(a.app().sitzung().wiederherstellbar().is_none());
        a.projekt().clone()
    };
    let gestoppt = durchgang(false);
    let k = &gestoppt.spuren[0].kanal.automation;
    assert_eq!(k.modus, AutomationsModus::Touch, "Bezug: nach Stop steht Write auf Touch");
    let beendet = durchgang(true);
    let b = &beendet.spuren[0].kanal.automation;
    assert_eq!(b.modus, AutomationsModus::Touch, "nach Strg+Q im Write-Durchgang bleibt der Kanal auf Write: Das nächste Play überschreibt die Kurve");
    // der Durchgang ist abgeschlossen wie beim Stop: überschriebenes Stück flach, ausgedünnt
    let punkte = |x: &Automation| x.kurve(&AutomationsZiel::Lautstaerke).unwrap().punkte.clone();
    let (pg, pb) = (punkte(k), punkte(b));
    let flach = Skala::Pegel.normiert(-6.0);
    assert!((pb[0].wert - flach).abs() < 1e-3, "die Kurve beginnt mit dem geschriebenen Wert: {:?}", &pb[..3.min(pb.len())]);
    assert!(pb.len() <= pg.len() + 2, "nach Strg+Q ist der Durchgang nicht ausgedünnt: {} Punkte, mit Stop {}", pb.len(), pg.len());
}

/// Projektwechsel über „Zuletzt“ während einer Aufnahme: Das alte Projekt behält die Aufnahme
/// (als Version „Automatisch vor Projektwechsel“), das neue bekommt nichts davon ab.
#[test]
fn projektwechsel_waehrend_der_aufnahme_behaelt_die_aufnahme() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let anders = tmp.path().join("zwei").join("Anderes");
    std::fs::create_dir_all(anders.parent().unwrap()).unwrap();
    let soll = anderes_projekt(&anders);
    let mut a = starten(&tmp.path().join("eins"));
    a.spur("Audiospur");
    a.h.state_mut().einstellen(|p, _, _| {
        p.spuren[0].aufnahme = true;
        p.metronom.einzaehler_takte = 0;
    });
    a.sichern();
    a.taste(Key::R, Modifiers::NONE);
    a.bis(5.0, "Aufnahme läuft", |x| x.status().nimmt_auf);
    a.warten(0.8);
    a.projekt_oeffnen(&anders);
    a.warten(0.5);
    assert!(!a.app().status().spielt && !a.app().status().nimmt_auf, "nach dem Wechsel steht der Transport");
    assert!(*a.projekt() == soll, "das neue Projekt ist unverändert geöffnet");
    let wurzel = a.beenden();
    assert!(wurzel.ends_with("zwei"));
    // zurück ins erste Projekt: die Aufnahme ist da
    let a = starten(&tmp.path().join("eins"));
    let spur = &a.projekt().spuren[0];
    assert_eq!(spur.clips.len(), 1, "die Aufnahme, die beim Projektwechsel lief, fehlt im alten Projekt");
    assert!(spur.clips[0].laenge > 0.5);
}
