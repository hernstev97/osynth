//! Aufnahme ohne Mikrofon und ohne Ton: Engine ohne Audio-Gerät nimmt auf der Spur mit R
//! auf, die Oberfläche übernimmt die Datei ins Projekt (Name „<Spur>“, weitere „<Spur> (01)“, Aufnahmeordner im
//! Projekt, Rohdatei danach weg).
use osynth::app::{AUFNAHMEN, aufnahme_uebernehmen};
use osynth::sitzung::Sitzung;
use osynth_engine::{Befehl, Engine, Ereignis, Konfig};
use osynth_modell::{ClipInhalt, SpurArt};
use std::time::{Duration, Instant};

#[test]
fn aufnahme_landet_im_projekt() {
    let tmp = tempfile::tempdir().unwrap();
    let mut s = Sitzung::neu(&tmp.path().join("Aufnahmetest"), "Aufnahmetest").unwrap();
    let spur = s.projekt.spur_hinzufuegen("Gesang", SpurArt::Audio);
    spur.aufnahme = true;
    let spur_id = spur.id.clone();
    s.projekt.metronom.einzaehler_takte = 0;

    let engine = Engine::ohne_audio(Konfig { verbinden: false, ausgang_db: -30.0, eingaenge_verbinden: false, ..Default::default() }, s.sample_quelle());
    engine.aufnahme_ordner_setzen(s.ordner().join(AUFNAHMEN));
    engine.projekt(&s.projekt);
    engine.befehl(Befehl::Springen(8.0));
    engine.befehl(Befehl::Aufnahme);
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(800) {
        engine.projekt(&s.projekt);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(engine.status().nimmt_auf, "Engine nimmt nicht auf");
    engine.befehl(Befehl::Stop);

    let mut lauf = Vec::new();
    let mut datei = None;
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(5) && datei.is_none() {
        for e in engine.ereignisse() {
            if let Ereignis::AudioAufgenommen { spur_id: id, datei: d, position } = e {
                assert_eq!(id, spur_id);
                assert!(d.starts_with(s.ordner().join(AUFNAHMEN)), "Aufnahme liegt in {}", d.display());
                assert!((position - 8.0).abs() < 0.01, "Position {position}");
                aufnahme_uebernehmen(&mut s, &id, &d, position, &mut lauf).unwrap();
                datei = Some(d);
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let datei = datei.expect("kein AudioAufgenommen");
    assert!(!datei.exists(), "Rohdatei sollte nach der Übernahme weg sein");
    let spur = s.projekt.spur(&spur_id).unwrap();
    assert_eq!(spur.clips.len(), 1);
    let c = &spur.clips[0];
    assert_eq!(c.name, "Gesang");
    assert_eq!(c.position, 8.0);
    assert!(c.laenge > 0.5, "Länge {}", c.laenge);
    let ClipInhalt::Audio(a) = &c.inhalt else { panic!() };
    assert!(s.sample_pfad(&a.sample).exists(), "Sample nicht im Projekt");
}
