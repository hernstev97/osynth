//! Antworten vom 1.12.2026 zu den Blenden, durch die echte App mit simulierter Maus (Engine ohne
//! Audio-Gerät, nie hörbar):
//!
//! * **af-58 (OSY-54):** Eine mit dem Blende-Werkzeug gezogene Überblendung liegt immer mittig auf
//!   der Clipgrenze. Die gezogene Strecke bestimmt nur die Länge. Reicht das Material eines Clips
//!   auf einer Seite nicht, wird sie so weit gekürzt, dass sie mittig bleibt. Asymmetrische
//!   Überblendungen aus gespeicherten Projekten bleiben, wie sie sind.
//! * **OSY-88:** Gebogene Blendenkurven. Senkrechtes Ziehen im Inneren einer Blende mit dem
//!   Blende-Werkzeug biegt sie, Doppelklick macht sie gerade, waagrecht ändert weiter die Länge.
//!   Die Biegung übersteht Sichern, Schließen und Öffnen; was die App abspielt, gleicht dem
//!   Export; geklebte Clips klingen wie vorher.
mod pruefhilfe;
use eframe::egui::{Key, Modifiers, PointerButton, Pos2, vec2};
use osynth::arrangement::werkzeuge::{audio_kleben_rendern, kleben};
use osynth::sitzung::Sitzung;
use osynth_engine::Befehl;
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
    a.taste(Key::Z, STRG);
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
    a.taste(Key::Z, STRG);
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

// ---------------------------------------------------------------------------------------
// OSY-88 Gebogene Blendenkurven
// ---------------------------------------------------------------------------------------

fn biegungen(a: &Pr, id: &str) -> (f64, f64) {
    let x = audio(a, id);
    (x.einblenden_biegung, x.ausblenden_biegung)
}

/// Senkrecht im Inneren der Blende ziehen biegt (nach oben bauchig, nach unten hohl), waagrecht
/// ändert weiter die Länge, Doppelklick macht gerade; die Biegung übersteht Sichern, Schließen
/// und neu Öffnen, und der Export klingt danach bitgleich.
#[test]
fn blende_biegen_sichern_neu_oeffnen() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let (mut a, s) = mit_sample(tmp.path());
    let mut id = String::new();
    a.h.state_mut().einstellen(|p, _, _| id = clip(p, &s, "A", 0.0, 8.0, 0.0));
    a.warten(0.6);
    werkzeug(&mut a, "Blende");
    // Blenden wie bisher: am Anfang nach rechts, am Ende nach links
    let (p0, p1) = (a.in_spur(0, 0.1), a.in_spur(0, 2.0));
    ziehen(&mut a, p0, p1);
    let (p0, p1) = (a.in_spur(0, 7.9), a.in_spur(0, 6.0));
    ziehen(&mut a, p0, p1);
    let x = audio(&a, &id);
    assert!((x.einblenden - 2.0).abs() < 0.03 && (x.ausblenden - 2.0).abs() < 0.03, "{x:?}");
    assert_eq!(biegungen(&a, &id), (0.0, 0.0), "neue Blenden sind gerade");
    let laengen = (x.einblenden, x.ausblenden);

    // in der Einblende 30 Punkte nach oben: bauchig 50 %; die Länge bleibt
    let p = a.in_spur(0, 1.0);
    ziehen(&mut a, p, p - vec2(0.0, 30.0));
    assert_eq!(biegungen(&a, &id), (0.5, 0.0));
    // in der Ausblende 15 Punkte nach unten: hohl 25 %
    let p = a.in_spur(0, 7.0);
    ziehen(&mut a, p, p + vec2(0.0, 15.0));
    assert_eq!(biegungen(&a, &id), (0.5, -0.25));
    let x = audio(&a, &id);
    assert_eq!((x.einblenden, x.ausblenden), laengen, "Biegen ändert die Länge nicht");
    // weiter als der ganze Weg: begrenzt auf ganz hohl
    ziehen(&mut a, p, p + vec2(0.0, 200.0));
    assert_eq!(biegungen(&a, &id), (0.5, -1.0));
    a.taste(Key::Z, STRG);
    assert_eq!(biegungen(&a, &id), (0.5, -0.25), "Strg+Z: ein Schritt je Ziehen");
    // waagrecht in der Blende ziehen ändert weiter die Länge (vom Clipanfang bis zur Maus)
    let (p0, p1) = (a.in_spur(0, 1.0), a.in_spur(0, 3.0));
    ziehen(&mut a, p0, p1);
    let x = audio(&a, &id);
    assert!((x.einblenden - 3.0).abs() < 0.03, "waagrecht: Länge {}", x.einblenden);
    assert_eq!(biegungen(&a, &id), (0.5, -0.25), "die Biegung bleibt dabei");

    // sichern, beenden, neu öffnen: dieselbe Biegung, derselbe Klang
    a.sichern();
    let vorher = a.projekt().clone();
    let export_vorher = a.export("vorher.wav", 0.0, 8.0);
    let wurzel = a.beenden();
    let mut a = starten(&wurzel);
    assert_eq!(a.projekt(), &vorher, "das geladene Projekt gleicht dem gesicherten");
    assert_eq!(biegungen(&a, &id), (0.5, -0.25), "nach dem Neustart");
    assert!(!a.app().sitzung().ungespeichert());
    let export_nachher = a.export("nachher.wav", 0.0, 8.0);
    assert!(export_vorher == export_nachher, "nach dem Neustart klingt der Export bitgleich");
    // und er folgt der Kurve: nach einem Viertel der Einblende (3 Schläge, bauchig 50 % = Wurzel)
    // liegt die Spitze beim halben Pegel, gerade wäre es ein Viertel
    let i = (0.75 * 0.5 * SR as f64) as usize;
    let sp = spitze(&export_nachher[2 * (i - 300)..2 * (i + 300)]) as f64;
    assert!((sp - AMP * 0.5).abs() < 0.02, "Viertel der Einblende: Spitze {sp}");

    // Doppelklick in die Blende macht sie gerade; Strg+Z holt die Biegung zurück
    a.warten(0.4);
    werkzeug(&mut a, "Blende");
    let p = a.in_spur(0, 1.0);
    a.doppelklick(p);
    assert_eq!(biegungen(&a, &id), (0.0, -0.25), "Doppelklick: gerade");
    assert!((audio(&a, &id).einblenden - 3.0).abs() < 0.03, "die Blende selbst bleibt");
    a.taste(Key::Z, STRG);
    assert_eq!(biegungen(&a, &id), (0.5, -0.25));
    // mit dem Zeiger biegt nichts: senkrechtes Ziehen in der Blende verschiebt nur (bleibt auf der Spur)
    werkzeug(&mut a, "Zeiger");
    let p = a.in_spur(0, 1.0);
    ziehen(&mut a, p, p - vec2(0.0, 12.0));
    assert_eq!(biegungen(&a, &id), (0.5, -0.25));
}

/// In einer Überblendung bekommen beide Seiten dieselbe Biegung; Alt+Klick entfernt die
/// Überblendung samt Biegung.
#[test]
fn ueberblendung_biegt_auf_beiden_seiten() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let (mut a, s) = mit_sample(tmp.path());
    let mut ids = Vec::new();
    a.h.state_mut().einstellen(|p, _, _| {
        ids.push(clip(p, &s, "A", 0.0, 8.0, 0.0));
        ids.push(clip(p, &s, "B", 8.0, 6.0, 8.0));
    });
    let (ia, ib) = (ids[0].clone(), ids[1].clone());
    a.warten(0.6);
    werkzeug(&mut a, "Blende");
    let (p0, p1) = (a.in_spur(0, 6.0), a.in_spur(0, 10.0));
    ziehen(&mut a, p0, p1);
    assert!(nah(ueber(&a, &ia, &ib), 2.0));
    // rechts der Grenze (Einblende von B) 30 Punkte nach oben
    let p = a.in_spur(0, 9.0);
    ziehen(&mut a, p, p - vec2(0.0, 30.0));
    assert_eq!((biegungen(&a, &ia).1, biegungen(&a, &ib).0), (0.5, 0.5), "beide Seiten gleich gebogen");
    assert_eq!((biegungen(&a, &ia).0, biegungen(&a, &ib).1), (0.0, 0.0), "die anderen Blenden nicht");
    // links der Grenze (Ausblende von A) weiter nach oben: wieder beide
    let p = a.in_spur(0, 7.0);
    ziehen(&mut a, p, p - vec2(0.0, 12.0));
    assert_eq!((biegungen(&a, &ia).1, biegungen(&a, &ib).0), (0.7, 0.7));
    // gleiche Leistung bei 50 %: dasselbe Signal in beiden Clips, in der Mitte +3 dB
    let p = a.in_spur(0, 7.0);
    ziehen(&mut a, p, p + vec2(0.0, 12.0));
    assert_eq!((biegungen(&a, &ia).1, biegungen(&a, &ib).0), (0.5, 0.5));
    let export = a.export("gleiche-leistung.wav", 0.0, 12.0);
    let i = 8 * SR as usize / 2;
    let sp = spitze(&export[2 * (i - 300)..2 * (i + 300)]) as f64;
    assert!((sp - AMP * std::f64::consts::SQRT_2).abs() < 0.02, "Mitte der Überblendung: Spitze {sp}");
    // Alt+Klick entfernt die Überblendung auf beiden Seiten, die Biegung geht mit
    let p = a.in_spur(0, 9.0);
    a.h.event(eframe::egui::Event::ModifiersChanged(Modifiers::ALT));
    a.hin(p);
    a.maus(p, PointerButton::Primary, true, Modifiers::ALT);
    a.maus(p, PointerButton::Primary, false, Modifiers::ALT);
    a.h.event(eframe::egui::Event::ModifiersChanged(Modifiers::NONE));
    a.schritte(24);
    assert_eq!(ueber(&a, &ia, &ib), (0.0, 0.0, 0.0, 0.0));
    assert_eq!((biegungen(&a, &ia).1, biegungen(&a, &ib).0), (0.0, 0.0));
}

fn lesen(pfad: &std::path::Path) -> Vec<f32> {
    hound::WavReader::open(pfad).unwrap().samples::<f32>().map(|s| s.unwrap()).collect()
}

/// Was die App abspielt (Leertaste, Engine ohne Audio-Gerät schreibt den Master mit), gleicht
/// dem Export, mit gebogener Ein- und Ausblende und einer gebogenen Überblendung.
#[test]
fn app_wiedergabe_mit_biegung_gleicht_dem_export() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let (mut a, s) = mit_sample(tmp.path());
    a.h.state_mut().einstellen(|p, _, _| {
        let ia = clip(p, &s, "A", 0.0, 3.0, 0.0);
        let ib = clip(p, &s, "B", 3.0, 3.0, 3.0);
        for c in &mut p.spuren[0].clips {
            let links = c.id == ia;
            let ClipInhalt::Audio(x) = &mut c.inhalt else { continue };
            if links {
                (x.einblenden, x.einblenden_biegung) = (1.5, 0.6);
                (x.ausblenden, x.ueber_ende, x.ausblenden_biegung) = (0.5, 0.5, 0.5);
            } else {
                (x.einblenden, x.ueber_anfang, x.einblenden_biegung) = (0.5, 0.5, 0.5);
                (x.ausblenden, x.ausblenden_biegung) = (2.0, -0.8);
            }
        }
        let _ = ib;
    });
    a.sichern();
    // der Export kennt keinen Kopfhörer-Deckel: für den Vergleich aus
    a.app().engine().unwrap().befehl(Befehl::KopfhoererModus { an: false, deckel_db: 0.0 });
    let export = a.export("export.wav", 0.0, 8.0);
    assert!(spitze(&export) > 0.3);
    a.taste(Key::Enter, Modifiers::NONE);
    a.taste(Key::Space, Modifiers::NONE);
    a.bis(5.0, "Wiedergabe", |x| x.status().spielt);
    a.warten(3.6);
    a.taste(Key::Space, Modifiers::NONE);
    a.bis(5.0, "Stop", |x| !x.status().spielt);
    let wurzel = a.beenden();
    let mit = lesen(&wurzel.join("mitschnitt.wav"));
    // Beginn der Wiedergabe im Mitschnitt: der erste Ton (die Einblende beginnt bei null)
    let erster = |v: &[f32]| v.chunks(2).position(|c| c[0] != 0.0 || c[1] != 0.0).expect("Ton");
    let versatz = erster(&mit) - erster(&export);
    // drei Sekunden: beide Clips ganz, mit allen vier Blenden
    let n = 3 * SR as usize;
    let groesste = (0..n).map(|i| (mit[2 * (i + versatz)] - export[2 * i]).abs().max((mit[2 * (i + versatz) + 1] - export[2 * i + 1]).abs())).fold(0f32, f32::max);
    assert!(groesste <= 1e-4 * AMP as f32, "Wiedergabe der App weicht vom Export ab: {groesste:e}");
}

/// Kleben rendert mit derselben Engine: Zwei Clips mit gebogenen Blenden klingen geklebt wie
/// vorher (ohne die 2-ms-Kantenblende ganz außen).
#[test]
fn kleben_mit_gebogenen_blenden_klingt_wie_vorher() {
    let tmp = tempfile::tempdir().unwrap();
    let wav = tmp.path().join("sinus.wav");
    wav_sinus(&wav, 220.0, AMP, SEK);
    let mut s = Sitzung::neu(&tmp.path().join("Projekt"), "Kleben").unwrap();
    s.projekt.tempo = 120.0;
    s.projekt.spur_hinzufuegen("Audio", SpurArt::Audio);
    let info = s.sample_importieren(&wav).unwrap();
    let ia = clip(&mut s.projekt, &info.sample, "A", 0.0, 2.0, 0.0);
    let ib = clip(&mut s.projekt, &info.sample, "B", 2.5, 3.0, 1.0);
    for c in &mut s.projekt.spuren[0].clips {
        let ClipInhalt::Audio(x) = &mut c.inhalt else { continue };
        (x.einblenden, x.einblenden_biegung, x.ausblenden, x.ausblenden_biegung) = (0.75, 0.5, 1.0, -0.6);
    }
    let vorher = export(&s, &tmp.path().join("vorher.wav"), 0.0, 6.0);
    let g = kleben(&mut s.projekt, &[ia.clone(), ib.clone()]);
    assert_eq!(g.rendern, vec![vec![ia, ib]], "mit Blenden dazwischen wird gerendert");
    audio_kleben_rendern(&mut s, &g.rendern[0], SR).unwrap();
    assert_eq!(s.projekt.spuren[0].clips.len(), 1);
    let ClipInhalt::Audio(x) = &s.projekt.spuren[0].clips[0].inhalt else { panic!() };
    assert_eq!((x.einblenden, x.einblenden_biegung, x.ausblenden, x.ausblenden_biegung), (0.0, 0.0, 0.0, 0.0), "die Blenden stecken in der Datei");
    let nachher = export(&s, &tmp.path().join("nachher.wav"), 0.0, 6.0);
    let kante = (0.002 * SR as f64) as usize + 2;
    let ende = (5.5 * 0.5 * SR as f64) as usize;
    let groesste = (2 * kante..2 * (ende - kante)).map(|i| (vorher[i] - nachher[i]).abs()).fold(0f32, f32::max);
    assert!(groesste < 1e-4, "geklebt klingt anders: {groesste:e}");
    assert!(spitze(&vorher[2 * SR as usize / 2..2 * SR as usize]) > 0.3, "es klingt überhaupt etwas");
}
