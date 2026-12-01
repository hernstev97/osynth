//! af-53 (OSY-54, Stevens Antwort vom 1.12.2026): Stumme Clips klingen im geklebten Clip wieder
//! mit. Hier durch die echte App: Audioclips auf einer Spur, einer mit dem Stumm-Werkzeug stumm
//! geschaltet, mit dem Kleben-Werkzeug zusammengefügt. Beleg im Export und in der Wiedergabe der
//! App (Leertaste, die Engine schreibt den Master mit, ohne Audio-Gerät, nie hörbar): Der vorher
//! stumme Clip ist zu hören, und zwar so, wie er nicht stumm klang.
mod pruefhilfe;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2};
use osynth_engine::Befehl;
use osynth_modell::*;
use pruefhilfe::*;

fn umschalt_klick(a: &mut Pr, p: Pos2) {
    let mods = Modifiers::SHIFT;
    a.h.event(Event::ModifiersChanged(mods));
    a.maus(p, PointerButton::Primary, true, mods);
    a.maus(p, PointerButton::Primary, false, mods);
    a.h.event(Event::ModifiersChanged(Modifiers::NONE));
    a.schritte(24);
}

fn werkzeug(a: &mut Pr, name: &str) {
    a.klick_auf("Linksklick-Werkzeug");
    a.klick_auf(name);
}

/// Größte Abweichung zweier Stereo-Aufnahmen (verschränkt) in den Samples `von..bis`; `y` beginnt
/// `versatz` Samples später.
fn abweichung(x: &[f32], y: &[f32], versatz: usize, von: usize, bis: usize) -> f32 {
    (von..bis).map(|i| (x[2 * i] - y[2 * (i + versatz)]).abs().max((x[2 * i + 1] - y[2 * (i + versatz) + 1]).abs())).fold(0f32, f32::max)
}

#[test]
fn stummer_audioclip_klingt_nach_dem_kleben_in_export_und_wiedergabe() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    a.spur("Audiospur");
    let ton = tmp.path().join("ton.wav");
    wav_sinus(&ton, 220.0, 0.25, 3.0);
    let info = a.h.state_mut().sitzung_mut().sample_importieren(&ton).expect("Import");
    let sample = info.sample;
    a.h.state_mut().einstellen(move |p, _, _| {
        p.tempo = 120.0;
        p.metronom.an = false;
        // A 0..2, Lücke, B 3..5 mit anderem Ausschnitt und Pegel (muss gerendert werden)
        p.spuren[0].clip_hinzufuegen("A", 0.0, 2.0, ClipInhalt::Audio(AudioClip::neu(sample.clone())));
        let mut b = AudioClip::neu(sample);
        b.versatz_s = 1.0;
        b.pegel_db = -6.0;
        p.spuren[0].clip_hinzufuegen("B", 3.0, 2.0, ClipInhalt::Audio(b));
    });
    a.schritte(4);
    let sr = SR as usize;
    // Bereich von B in Samples (120 BPM: ein Schlag = 0,5 s), ohne die 2-ms-Kanten
    let kante = sr / 500 + 2;
    let (b_von, b_bis) = (3 * sr / 2 + kante, 5 * sr / 2 - kante);

    // 1. beide klingen: so soll es nach dem Kleben wieder klingen
    let soll = a.export("soll.wav", 0.0, 6.0);
    assert!(spitze(&soll[2 * b_von..2 * b_bis]) > 0.05, "B klingt");

    // 2. B mit dem Stumm-Werkzeug stumm schalten: Stille in seinem Bereich
    werkzeug(&mut a, "Stumm");
    let (pa, pb) = (a.in_spur(0, 1.0), a.in_spur(0, 4.0));
    a.klick(pb);
    assert_eq!(a.projekt().spuren[0].clips.iter().map(|c| c.stumm).collect::<Vec<_>>(), vec![false, true]);
    let stumm = a.export("stumm.wav", 0.0, 6.0);
    assert!(spitze(&stumm[2 * (b_von - kante)..2 * (b_bis + kante)]) < 1e-6, "ein stummer Clip klingt nicht");

    // 3. beide wählen und mit dem Kleben-Werkzeug zusammenfügen (rendert eine neue Datei)
    werkzeug(&mut a, "Kleben");
    a.klick(pa);
    umschalt_klick(&mut a, pb);
    assert_eq!(a.app().auswahl().clips.len(), 2);
    a.klick(pb);
    a.bis(20.0, "Kleben", |x| x.projekt().spuren[0].clips.len() == 1);
    let c = &a.projekt().spuren[0].clips[0];
    assert_eq!((c.position, c.laenge, c.stumm), (0.0, 5.0, false), "ein Clip über die ganze Länge, nicht stumm");
    assert!(matches!(c.inhalt, ClipInhalt::Audio(_)));

    // 4. Export: Der vorher stumme Clip klingt wie nicht stumm
    let ist = a.export("ist.wav", 0.0, 6.0);
    assert!(spitze(&ist[2 * b_von..2 * b_bis]) > 0.05, "im Export ist der vorher stumme Clip zu hören");
    let d = abweichung(&soll, &ist, 0, kante, 5 * sr / 2 - kante);
    assert!(d < 1e-4, "Export nach dem Kleben weicht vom Export mit nicht stummem Clip ab: {d}");

    // 5. Wiedergabe der App (Mitschnitt des Masters), ohne Kopfhörer-Deckel wie der Export
    a.sichern();
    a.app().engine().unwrap().befehl(Befehl::KopfhoererModus { an: false, deckel_db: 0.0 });
    a.taste(Key::Enter, Modifiers::NONE);
    a.taste(Key::Space, Modifiers::NONE);
    a.bis(5.0, "Wiedergabe", |x| x.status().spielt);
    a.bis(10.0, "Wiedergabe bis hinter den Clip", |x| x.status().position >= 5.6);
    a.taste(Key::Space, Modifiers::NONE);
    a.bis(5.0, "Stop", |x| !x.status().spielt);
    let wurzel = a.beenden();
    let mit: Vec<f32> = hound::WavReader::open(wurzel.join("mitschnitt.wav")).unwrap().samples::<f32>().map(|s| s.unwrap()).collect();
    let erster = |v: &[f32]| v.chunks(2).position(|c| c[0] != 0.0 || c[1] != 0.0).expect("Ton");
    let versatz = erster(&mit) - erster(&ist);
    assert!(spitze(&mit[2 * (b_von + versatz)..2 * (b_bis + versatz)]) > 0.05, "in der Wiedergabe ist der vorher stumme Clip zu hören");
    // ab 0,5 s: Am Beginn der Wiedergabe blendet die Engine kurz ein, der Export nicht
    let d = abweichung(&ist, &mit, versatz, sr / 2, 5 * sr / 2 - kante);
    assert!(d < 1e-4, "Wiedergabe weicht vom Export ab: {d}");
}
