//! OSY-27: Drummer und Werks-Kits im Klartext der Versionen.

use projektstand::modell::drummer::{DrummerEinstellungen, KitArt, MusterDrummer, Stil};
use projektstand::modell::{DrumKit, Klang, Muster};
use projektstand::vergleich::Art;
use projektstand::{Inhalt, Projekt, SampleVerweis, SpurArt, vergleiche};

fn texte(a: &[projektstand::Aenderung]) -> Vec<String> {
    a.iter().map(|x| x.to_string()).collect()
}

fn sample(datei: &str) -> SampleVerweis {
    SampleVerweis { datei: datei.into(), inhalt: Inhalt::von_bytes(datei.as_bytes()), bytes: 1 }
}

fn kit(art: KitArt) -> DrumKit {
    let mut k = DrumKit::default();
    for (name, ton) in [("Kick", 36u8), ("Clap", 39), ("Hat zu", 42)] {
        k.klang_setzen(Klang::neu(name, ton, sample(&format!("{} {name}.wav", art.name()))));
    }
    k.werk = Some(art);
    k
}

/// Was der Drummer schriebe, steht hier von Hand im Muster: Der Vergleich liest nur das Modell.
fn schreiben(m: &mut Muster, kick: &[u16], hat: &[u16]) {
    for (ton, name, steps) in [(36u8, "Kick", kick), (42, "Hat zu", hat)] {
        if m.zeile_fuer_ton(ton).is_none() {
            m.zeile_hinzufuegen(name, ton, 0);
        }
        let z = m.zeilen.iter_mut().find(|z| z.ton == ton).unwrap();
        z.leeren();
        for nr in steps {
            z.setzen(*nr, Some(100));
        }
    }
}

/// Spur „Drums“ mit dem Kit „Hart“ und dem Drummer-Clip „Techno · Aufbau“ über vier Takte.
fn projekt() -> (Projekt, String) {
    let mut p = Projekt::neu("Nacht", 132.0);
    p.spur_hinzufuegen("Drums", SpurArt::Midi).drumkit = Some(kit(KitArt::Hart));
    let mut m = Muster::neu("Techno · Aufbau");
    m.laenge = 64;
    m.drummer = Some(MusterDrummer::neu(DrummerEinstellungen::fuer_stil(Stil::Techno)));
    schreiben(&mut m, &[0, 4, 8, 12], &[2, 6, 10, 14]);
    let id = m.id.clone();
    p.muster_setzen(m);
    p.muster_clip_anlegen(0, &id, 0.0, 16.0).unwrap();
    (p, id)
}

fn bewegen(a: &Projekt, id: &str, f: impl FnOnce(&mut DrummerEinstellungen), kick: &[u16], hat: &[u16]) -> Projekt {
    let mut b = a.clone();
    let m = b.muster_mut(id).unwrap();
    f(&mut m.drummer.as_mut().unwrap().einstellungen);
    schreiben(m, kick, hat);
    b
}

#[test]
fn klartext_drummer() {
    let (a, id) = projekt();
    assert!(vergleiche(&a, &a).is_empty());
    // der Satz aus dem Auftrag: am Feld nach rechts gezogen und die Hats ausgeschaltet. Dabei
    // hat der Drummer drei Zeilen neu geschrieben; im Vergleich steht nur die Bewegung.
    let b = bewegen(
        &a,
        &id,
        |e| {
            e.komplex = 0.8;
            e.hats.an = false;
        },
        &[0, 3, 4, 8, 11, 12],
        &[],
    );
    let v = vergleiche(&a, &b);
    assert_eq!(texte(&v), ["Drummer ‚Techno · Aufbau‘: komplexer, Hats aus"]);
    assert_eq!(v[0].art, Art::Geaendert);
    // zurück
    assert_eq!(texte(&vergleiche(&b, &a)), ["Drummer ‚Techno · Aufbau‘: einfacher, Hats an"]);
    // Feld senkrecht, Regler einer Gruppe, Drehregler
    let c = bewegen(
        &a,
        &id,
        |e| {
            e.laut = 0.2;
            e.kick.menge = 0.9;
            e.percussion.menge = 0.1;
            e.fills = e.fills.mit_regler(0.9);
            e.swing = 0.3;
            e.ghosts = 0.0;
        },
        &[0, 4, 8, 12, 14],
        &[2, 6, 10, 14],
    );
    assert_eq!(texte(&vergleiche(&a, &c)), ["Drummer ‚Techno · Aufbau‘: leiser, mehr Kick, weniger Percussion, mehr Fills, Swing 0 % → 30 %, weniger Ghosts"]);
    // „Neu würfeln“ wechselt das Grundmuster: Der Name sagt es
    let mut d = bewegen(&a, &id, |e| e.saat = 99, &[0, 4, 6, 8, 12], &[2, 6, 10, 14]);
    d.muster_mut(&id).unwrap().name = "Techno · Treibend".into();
    assert_eq!(texte(&vergleiche(&a, &d)), ["Muster ‚Techno · Aufbau‘ umbenannt in ‚Techno · Treibend‘", "Drummer ‚Techno · Treibend‘: neu gewürfelt"]);
    // anderer Stil: der Swing des Stils ist kein eigener Satz
    let mut e = bewegen(&a, &id, |e| *e = e.clone().mit_stil(Stil::UkGarage), &[0, 10], &[2, 3, 6, 10, 14]);
    e.muster_mut(&id).unwrap().swing = 0.4;
    assert_eq!(texte(&vergleiche(&a, &e)), ["Drummer ‚Techno · Aufbau‘: Stil UK Garage statt Techno"]);
    // der Clip wird länger: neue Takte, dieselben Einstellungen
    let mut f = a.clone();
    f.muster_mut(&id).unwrap().laenge = 128;
    f.spuren[0].clips[0].laenge = 32.0;
    f.muster_clips_abgleichen();
    let t = texte(&vergleiche(&a, &f));
    assert!(t.contains(&"Drummer ‚Techno · Aufbau‘: Länge 4 → 8 Takte".to_string()), "{t:?}");
    assert!(!t.iter().any(|x| x.contains("Steps")), "{t:?}");
}

#[test]
fn klartext_von_hand_weiter_und_zurueck() {
    let (a, id) = projekt();
    // „Von Hand weiter“: ein Satz, auch wenn dabei eine leere Zeile wegfällt
    let mut leer = a.clone();
    leer.muster_mut(&id).unwrap().zeile_hinzufuegen("Rim", 37, 6);
    let mut b = leer.clone();
    {
        let m = b.muster_mut(&id).unwrap();
        m.drummer.as_mut().unwrap().an = false;
        m.zeilen.retain(|z| !z.steps.is_empty());
    }
    assert_eq!(texte(&vergleiche(&leer, &b)), ["Muster ‚Techno · Aufbau‘: Drummer abgeschaltet, von Hand weiter"]);
    // danach ein Step von Hand: wie bei jedem Muster
    let mut c = b.clone();
    c.muster_mut(&id).unwrap().zeilen[0].setzen(7, Some(90));
    assert_eq!(texte(&vergleiche(&b, &c)), ["Muster ‚Techno · Aufbau‘: ‚Kick‘ geändert (5 statt 4 Steps)"]);
    // beides in einer Version
    assert_eq!(texte(&vergleiche(&leer, &c)), ["Muster ‚Techno · Aufbau‘: Drummer abgeschaltet, von Hand weiter", "Muster ‚Techno · Aufbau‘: ‚Kick‘ geändert (5 statt 4 Steps)", "Muster ‚Techno · Aufbau‘: Zeile ‚Rim‘ gelöscht"]);
    // Schalter „Drummer“ wieder an
    let mut d = c.clone();
    {
        let m = d.muster_mut(&id).unwrap();
        m.drummer.as_mut().unwrap().an = true;
        m.zeilen[0].setzen(7, None);
    }
    assert_eq!(texte(&vergleiche(&c, &d)), ["Muster ‚Techno · Aufbau‘: Drummer wieder eingeschaltet (Techno)"]);
    // ein gewöhnliches Muster wird zum Drummer-Clip
    let mut e = a.clone();
    e.muster_mut(&id).unwrap().drummer = None;
    assert_eq!(texte(&vergleiche(&e, &a)), ["Muster ‚Techno · Aufbau‘: Drummer eingeschaltet (Techno)"]);
    // Steps anders bei denselben Einstellungen (von außen verändert): Zeile für Zeile wie sonst
    let mut f = a.clone();
    f.muster_mut(&id).unwrap().zeilen[0].setzen(0, None);
    assert_eq!(texte(&vergleiche(&a, &f)), ["Muster ‚Techno · Aufbau‘: ‚Kick‘ geändert (3 statt 4 Steps)"]);
}

#[test]
fn klartext_neuer_drummer_clip_und_werkskit() {
    let (a, id) = projekt();
    // neuer Drummer-Clip auf einer neuen Spur mit Werks-Kit
    let leer = Projekt::neu("Nacht", 132.0);
    let t = texte(&vergleiche(&leer, &a));
    assert!(t.contains(&"Drummer ‚Techno · Aufbau‘ neu (Techno)".to_string()), "{t:?}");
    assert!(!t.iter().any(|x| x.contains("Klang ‚")), "ein Werks-Kit ist kein Satz je Klang: {t:?}");
    // Kit wechseln: ein Satz statt dreier ersetzter Samples
    let mut b = a.clone();
    b.spuren[0].drumkit = Some(kit(KitArt::Rund));
    // (die Klänge behalten beim Wechsel ihre IDs; hier genügt, dass der Satz allein steht)
    assert_eq!(texte(&vergleiche(&a, &b)), ["Drum-Kit auf ‚Drums‘: Werks-Kit ‚Rund‘ statt ‚Hart‘"]);
    // ein leeres Kit bekommt ein Werks-Kit
    let mut c = a.clone();
    c.spuren[0].drumkit = Some(DrumKit::default());
    assert_eq!(texte(&vergleiche(&c, &a)), ["Drum-Kit auf ‚Drums‘: Werks-Kit ‚Hart‘ geladen"]);
    // am Klang drehen ist weiter ein eigener Satz
    let mut d = a.clone();
    d.spuren[0].drumkit.as_mut().unwrap().klang_mut(36).unwrap().lautstaerke_db = -3.0;
    assert_eq!(texte(&vergleiche(&a, &d)), ["Klang ‚Kick‘ auf ‚Drums‘: Lautstärke 0,0 dB → −3,0 dB"]);
    let _ = id;
}
