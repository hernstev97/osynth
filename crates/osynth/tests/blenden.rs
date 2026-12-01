//! Antworten vom 1.12.2026 zu den Blenden, durch die echte App mit simulierter Maus (Engine ohne
//! Audio-Gerät, nie hörbar):
//!
//! * **af-58 (OSY-54):** Eine mit dem Blende-Werkzeug gezogene Überblendung liegt immer mittig auf
//!   der Clipgrenze. Die gezogene Strecke bestimmt nur die Länge. Reicht das Material eines Clips
//!   auf einer Seite nicht, wird sie so weit gekürzt, dass sie mittig bleibt. Asymmetrische
//!   Überblendungen aus gespeicherten Projekten bleiben, wie sie sind.
mod pruefhilfe;
use eframe::egui::{Modifiers, PointerButton, Pos2};
use osynth::sitzung::Sitzung;
use osynth_modell::*;
use pruefhilfe::*;

/// Sinus von 8 s: bei 120 BPM 16 Schläge.
const SEK: f64 = 8.0;
const AMP: f64 = 0.5;

fn audio(a: &Pr, id: &str) -> AudioClip {
    let c = a.projekt().spuren.iter().flat_map(|s| &s.clips).find(|c| c.id == id).expect("Clip");
    match &c.inhalt {
        ClipInhalt::Audio(x) => x.clone(),
        _ => panic!("kein Audioclip"),
    }
}

/// (Ausblende links, über das Ende hinaus, Einblende rechts, vor dem Anfang) einer Überblendung.
fn ueber(a: &Pr, links: &str, rechts: &str) -> (f64, f64, f64, f64) {
    let (x, y) = (audio(a, links), audio(a, rechts));
    (x.ausblenden, x.ueber_ende, y.einblenden, y.ueber_anfang)
}

fn nah(ist: (f64, f64, f64, f64), soll: f64) -> bool {
    [ist.0, ist.1, ist.2, ist.3].iter().all(|v| (v - soll).abs() < 0.03)
}

/// Ein Audioclip auf Spur 0, der ab `versatz` Schlägen im Sample beginnt.
fn clip(p: &mut Projekt, s: &SampleVerweis, name: &str, position: f64, laenge: f64, versatz: f64) -> String {
    let mut a = AudioClip::neu(s.clone());
    a.quell_tempo = Some(120.0);
    a.versatz_s = versatz * 0.5;
    p.spuren[0].clip_hinzufuegen(name, position, laenge, ClipInhalt::Audio(a)).id.clone()
}

/// App mit einer Audiospur und dem importierten Sinus; liefert den Verweis auf das Sample.
fn mit_sample(tmp: &std::path::Path) -> (Pr, SampleVerweis) {
    let mut a = starten(tmp);
    a.spur("Audiospur");
    let wav = tmp.join("sinus.wav");
    wav_sinus(&wav, 220.0, AMP, SEK);
    let info = a.h.state_mut().sitzung_mut().sample_importieren(&wav).unwrap();
    a.h.state_mut().einstellen(|p, _, _| {
        p.tempo = 120.0;
        p.metronom.an = false;
    });
    (a, info.sample)
}

fn werkzeug(a: &mut Pr, name: &str) {
    a.klick_auf("Linksklick-Werkzeug");
    a.klick_auf(name);
    a.schritte(4);
}

fn ziehen(a: &mut Pr, von: Pos2, nach: Pos2) {
    a.hin(von);
    a.maus(von, PointerButton::Primary, true, Modifiers::NONE);
    for i in 1..=8 {
        a.hin(von + (nach - von) * (i as f32 / 8.0));
    }
    a.maus(nach, PointerButton::Primary, false, Modifiers::NONE);
    a.schritte(24);
}

/// af-58: schief über die Grenze gezogen, die Überblendung liegt trotzdem mittig; wenig Material
/// kürzt sie mittig, ohne Material entsteht keine. Und sie klingt so: Dasselbe Signal läuft durch
/// beide Clips, also bleibt der Pegel über die ganze Überblendung gleich.
#[test]
fn ueberblendung_liegt_mittig_auf_der_grenze() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let (mut a, s) = mit_sample(tmp.path());
    let mut ids = Vec::new();
    a.h.state_mut().einstellen(|p, _, _| {
        // A und B wie nach einem Schnitt bei Schlag 8: B setzt das Sample fort
        ids.push(clip(p, &s, "A", 0.0, 8.0, 0.0));
        ids.push(clip(p, &s, "B", 8.0, 4.0, 8.0));
        // C hat vor seinem Anfang nur einen halben Schlag Ton, D gar keinen
        ids.push(clip(p, &s, "C", 12.0, 2.0, 0.5));
        ids.push(clip(p, &s, "D", 14.0, 2.0, 0.0));
    });
    let [ia, ib, ic, id] = [ids[0].clone(), ids[1].clone(), ids[2].clone(), ids[3].clone()];
    // die Länge der Samples kommt aus den Wellenform-Übersichten (im Hintergrund berechnet)
    a.warten(1.0);
    werkzeug(&mut a, "Blende");

    // von 7,5 bis 9,5 über die Grenze bei 8: zwei Schläge lang, je einer links und rechts
    let (p0, p1) = (a.in_spur(0, 7.5), a.in_spur(0, 9.5));
    ziehen(&mut a, p0, p1);
    let u = ueber(&a, &ia, &ib);
    assert!(nah(u, 1.0), "mittig auf der Grenze, je 1 Schlag: {u:?}");
    assert!((u.0 - u.1).abs() < 1e-9 && (u.2 - u.3).abs() < 1e-9 && (u.0 - u.2).abs() < 1e-9, "genau gleich lang auf beiden Seiten: {u:?}");
    // andersherum gezogen (von rechts nach links, schief nach links): ebenso mittig
    let (p0, p1) = (a.in_spur(0, 8.5), a.in_spur(0, 5.5));
    ziehen(&mut a, p0, p1);
    let u = ueber(&a, &ia, &ib);
    assert!(nah(u, 1.5), "drei Schläge lang, je 1,5: {u:?}");

    // C hat nur 0,5 Schläge vor seinem Anfang: von 10,5 bis 13,5 gezogen (Wunsch 1,5 je Seite)
    // wird die Überblendung auf 0,5 je Seite gekürzt und bleibt mittig
    let (p0, p1) = (a.in_spur(0, 10.5), a.in_spur(0, 13.5));
    ziehen(&mut a, p0, p1);
    let u = ueber(&a, &ib, &ic);
    assert!(nah(u, 0.5) && (u.0 - u.3).abs() < 1e-9 && (u.1 - u.2).abs() < 1e-9, "gekürzt und mittig: {u:?}");

    // D beginnt am Anfang des Samples: keine Überblendung, nichts ändert sich
    let vorher = a.projekt().clone();
    let (p0, p1) = (a.in_spur(0, 13.6), a.in_spur(0, 14.4));
    ziehen(&mut a, p0, p1);
    assert_eq!(ueber(&a, &ic, &id), (0.0, 0.0, 0.0, 0.0));
    assert_eq!(a.projekt(), &vorher, "ohne Material bleibt alles, wie es war");

    // Strg+Z nimmt die letzte Überblendung zurück (ein Schritt je Ziehen)
    a.taste(eframe::egui::Key::Z, STRG);
    assert_eq!(ueber(&a, &ib, &ic), (0.0, 0.0, 0.0, 0.0), "Strg+Z");
    assert!(nah(ueber(&a, &ia, &ib), 1.5), "die erste bleibt");

    // So klingt es: A und B tragen dasselbe durchlaufende Signal, eine mittige lineare
    // Überblendung summiert sich überall zum Original (Spitze 0,5), ohne Loch und ohne Buckel
    let export = a.export("mittig.wav", 0.0, 12.0);
    let je_schlag = SR as usize / 2;
    for schlag in [6.0, 6.5, 7.0, 7.5, 8.0, 8.5, 9.0, 9.5, 10.0] {
        let i = (schlag * je_schlag as f64) as usize;
        let sp = spitze(&export[2 * i..2 * (i + 600)]);
        assert!((sp as f64 - AMP).abs() < 0.01, "Schlag {schlag}: Spitze {sp} statt {AMP}");
    }
}

/// Mitte des runden Blendengriffs eines Clips auf Spur 0 (Oberkante des Clipkörpers, unter dem
/// Kopf mit dem Namen): `schlag` = wo die Blende im Clip endet bzw. beginnt.
fn griff(a: &Pr, schlag: f64) -> Pos2 {
    let arr = a.app().arrangement();
    let zeile = arr.spur_lage(0).expect("Spur sichtbar");
    Pos2::new(arr.x_von(schlag), zeile.min.y + 4.0 + 17.0)
}

/// af-58: Auch der Blendengriff am Clip (Zeiger) hält eine Überblendung mittig: Beide Seiten
/// folgen, das Material begrenzt, Doppelklick entfernt sie auf beiden Seiten.
#[test]
fn blendengriff_haelt_die_ueberblendung_mittig() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let (mut a, s) = mit_sample(tmp.path());
    let mut ids = Vec::new();
    a.h.state_mut().einstellen(|p, _, _| {
        ids.push(clip(p, &s, "A", 0.0, 8.0, 0.0));
        // B hat vor seinem Anfang 3 Schläge Ton
        ids.push(clip(p, &s, "B", 8.0, 6.0, 3.0));
    });
    let (ia, ib) = (ids[0].clone(), ids[1].clone());
    a.warten(1.0);
    werkzeug(&mut a, "Blende");
    let (p0, p1) = (a.in_spur(0, 7.0), a.in_spur(0, 9.0));
    ziehen(&mut a, p0, p1);
    assert!(nah(ueber(&a, &ia, &ib), 1.0));

    // Zeiger: Einblendgriff von B (bei Schlag 9) um einen Schlag nach rechts
    werkzeug(&mut a, "Zeiger");
    let (p0, p1) = (griff(&a, 9.0), griff(&a, 10.0));
    ziehen(&mut a, p0, p1);
    let u = ueber(&a, &ia, &ib);
    assert!(nah(u, 2.0), "beide Seiten folgen dem Griff: {u:?}");
    // Ausblendgriff von A (jetzt bei Schlag 6) weit nach links: B hat nur 3 Schläge davor
    let (p0, p1) = (griff(&a, 6.0), griff(&a, 1.0));
    ziehen(&mut a, p0, p1);
    let u = ueber(&a, &ia, &ib);
    assert!(nah(u, 3.0), "das Material begrenzt, sie bleibt mittig: {u:?}");
    // Doppelklick auf den Griff entfernt die Überblendung auf beiden Seiten
    let p = griff(&a, 5.0);
    a.doppelklick(p);
    assert_eq!(ueber(&a, &ia, &ib), (0.0, 0.0, 0.0, 0.0));
    a.taste(eframe::egui::Key::Z, STRG);
    assert!(nah(ueber(&a, &ia, &ib), 3.0), "Strg+Z");
}

/// af-58: Eine asymmetrische Überblendung aus einem gespeicherten Projekt bleibt beim Laden, wie
/// sie ist (kein stilles Umrechnen), und das Projekt gilt danach nicht als geändert.
#[test]
fn alte_asymmetrische_ueberblendung_bleibt() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let wav = tmp.path().join("sinus.wav");
    wav_sinus(&wav, 220.0, AMP, SEK);
    let (ia, ib) = {
        let mut s = Sitzung::neu(&tmp.path().join("Projekt"), "Alt").unwrap();
        s.projekt.tempo = 120.0;
        s.projekt.spur_hinzufuegen("Audio", SpurArt::Audio);
        let info = s.sample_importieren(&wav).unwrap();
        let ia = clip(&mut s.projekt, &info.sample, "A", 0.0, 8.0, 0.0);
        let ib = clip(&mut s.projekt, &info.sample, "B", 8.0, 4.0, 8.0);
        // wie bis zum 1.12. gezogen: 0,5 Schläge links, 1,5 rechts der Grenze
        for c in &mut s.projekt.spuren[0].clips {
            let links = c.id == ia;
            if let ClipInhalt::Audio(x) = &mut c.inhalt {
                if links {
                    (x.ausblenden, x.ueber_ende) = (0.5, 1.5);
                } else {
                    (x.einblenden, x.ueber_anfang) = (1.5, 0.5);
                }
            }
        }
        s.speichern(None).unwrap();
        (ia, ib)
    };
    let mut a = starten(tmp.path());
    a.warten(0.5);
    assert_eq!(ueber(&a, &ia, &ib), (0.5, 1.5, 1.5, 0.5), "geladen, wie gespeichert");
    assert!(!a.app().sitzung().ungespeichert(), "das Laden ändert nichts");
    // auch ein Klick mit dem Blende-Werkzeug daneben rechnet nichts um
    werkzeug(&mut a, "Blende");
    let p = a.in_spur(0, 4.0);
    a.klick(p);
    assert_eq!(ueber(&a, &ia, &ib), (0.5, 1.5, 1.5, 0.5));
    assert!(!a.app().sitzung().ungespeichert());
}
