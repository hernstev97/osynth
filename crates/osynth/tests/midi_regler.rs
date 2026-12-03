//! MIDI-Regler (OSY-24) durch die echte App: Bereich unter den Noten umschalten, Punkte mit
//! der Maus setzen, ziehen und löschen, mit dem Stift zeichnen, mit den Noten kopieren,
//! Rückgängig. Dazu Clips teilen und kleben, Aufnahme übernehmen, und Speichern → Neu-Öffnen →
//! Export mit gleichem Ergebnis.
//!
//! Echte App mit Engine ohne Audio-Gerät (nie hörbar); Spur, Clip und Noten entstehen über
//! die Oberfläche wie bei Steven.
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::reglerspur::{Flaeche, MENUE_TIPP, Wahl};
use osynth::sitzung::Sitzung;
use osynth::{bearbeiten as b, theme};
use osynth_engine::{Engine, Export};
use osynth_modell::*;
use std::path::PathBuf;

const ZEIGER: &str = "Zeiger: auswählen, verschieben, Länge am rechten Rand, Alt kopiert, Doppelklick legt Note an";
const STIFT: &str = "Stift: Noten zeichnen";

struct Pr {
    h: Harness<'static, App>,
    _tmp: tempfile::TempDir,
}

impl Pr {
    fn app(&self) -> &App {
        self.h.state()
    }

    fn schritte(&mut self, n: usize) {
        for _ in 0..n {
            self.h.step();
        }
    }

    fn maus(&mut self, p: Pos2, an: bool, mods: Modifiers) {
        self.h.event(Event::PointerMoved(p));
        self.h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: an, modifiers: mods });
        self.h.step();
    }

    fn klick_mit(&mut self, p: Pos2, mods: Modifiers) {
        self.h.event(Event::ModifiersChanged(mods));
        self.h.event(Event::PointerMoved(p));
        self.h.step();
        self.maus(p, true, mods);
        self.maus(p, false, mods);
        self.h.event(Event::ModifiersChanged(Modifiers::NONE));
        // länger als die Doppelklick-Frist, damit der nächste Klick kein Doppelklick wird
        self.schritte(14);
    }

    fn klick(&mut self, p: Pos2) {
        self.klick_mit(p, Modifiers::NONE);
    }

    fn doppelklick(&mut self, p: Pos2) {
        self.h.event(Event::PointerMoved(p));
        self.schritte(14);
        for _ in 0..2 {
            self.maus(p, true, Modifiers::NONE);
            self.maus(p, false, Modifiers::NONE);
        }
        self.schritte(14);
    }

    /// Ziehen über die Zwischenpunkte `ueber` (Stift: freie Linie).
    fn ziehen_ueber(&mut self, weg: &[Pos2]) {
        self.h.event(Event::PointerMoved(weg[0]));
        self.h.step();
        self.maus(weg[0], true, Modifiers::NONE);
        for w in weg.windows(2) {
            for i in 1..=6 {
                self.h.event(Event::PointerMoved(w[0] + (w[1] - w[0]) * (i as f32 / 6.0)));
                self.h.step();
            }
        }
        self.maus(*weg.last().unwrap(), false, Modifiers::NONE);
        self.schritte(14);
    }

    fn ziehen(&mut self, von: Pos2, nach: Pos2) {
        self.ziehen_ueber(&[von, nach]);
    }

    fn knopf(&mut self, name: &str) -> Pos2 {
        self.h.step();
        self.h.query_all_by_label(name).last().map(|n| n.rect().center()).unwrap_or_else(|| panic!("{name} fehlt"))
    }

    fn gibt_es(&mut self, name: &str) -> bool {
        self.h.step();
        self.h.query_all_by_label(name).next().is_some()
    }

    fn klick_auf(&mut self, name: &str) {
        let p = self.knopf(name);
        self.klick(p);
    }

    fn taste(&mut self, key: Key, mods: Modifiers) {
        for gedrueckt in [true, false] {
            self.h.event(Event::Key { key, physical_key: None, pressed: gedrueckt, repeat: false, modifiers: mods });
            self.h.step();
        }
        self.schritte(2);
    }

    fn midi(&self) -> MidiClip {
        let id = self.app().pianoroll().clip.clone().expect("Clip im Editor");
        match &b::clip(self.app().projekt(), &id).unwrap().inhalt {
            ClipInhalt::Midi(m) => m.clone(),
            _ => panic!("kein MIDI-Clip"),
        }
    }

    /// Punkte des Reglers `art` als (Zeit, Wert); leer, wenn es die Spur nicht gibt.
    fn punkte(&self, art: ReglerArt) -> Vec<(f64, u16)> {
        self.midi().regler_spur(art).map(|r| r.punkte.iter().map(|p| (p.zeit, p.wert)).collect()).unwrap_or_default()
    }

    /// Bereich im Aufklappfeld wählen und seine Lage liefern.
    fn bereich(&mut self, eintrag: &str) -> Flaeche {
        self.klick_auf(MENUE_TIPP);
        self.klick_auf(eintrag);
        self.schritte(3);
        self.app().pianoroll().reglerflaeche().expect("Regler-Bereich")
    }

    fn wahl(&self) -> Wahl {
        self.app().pianoroll().regler.wahl
    }
}

fn ort(fl: &Flaeche, zeit: f64, wert: u16) -> Pos2 {
    pos2(fl.x(zeit), fl.y(wert))
}

/// Erlaubte Abweichung des Werts: ein Bildpunkt der Fläche.
fn stufe(fl: &Flaeche) -> i32 {
    (fl.art.max() as f32 / fl.rect.height()).ceil() as i32 + 1
}

fn nah(ist: &[(f64, u16)], soll: &[(f64, u16)], toleranz: i32) -> bool {
    ist.len() == soll.len() && ist.iter().zip(soll).all(|(a, b)| (a.0 - b.0).abs() < 1e-9 && (a.1 as i32 - b.1 as i32).abs() <= toleranz)
}

fn strg() -> Modifiers {
    Modifiers::COMMAND
}

/// App mit einer MIDI-Spur, einem Clip über 2 Takte (Schlag 0–8), Editor offen und den Noten
/// `(ton, anfang, ende)`, mit dem Stift gezeichnet; der Bereich unter den Noten ist höher
/// gezogen (feinere Werte).
fn mit_noten(noten: &[(u8, f64, f64)]) -> Pr {
    let tmp = tempfile::tempdir().unwrap();
    let app = App::aufbauen(&egui::Context::default(), None, Start::Vorfuehrung { ordner: tmp.path().join("Projekt"), mitschnitt: tmp.path().join("ton.wav") });
    let h = Harness::builder()
        .with_size(vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    let mut pr = Pr { h, _tmp: tmp };
    pr.schritte(4);
    pr.klick_auf("Spur hinzufügen");
    pr.klick_auf("MIDI-Spur");
    pr.klick_auf("Linksklick-Werkzeug");
    pr.klick_auf("Stift");
    let r = pr.app().arrangement().spur_lage(0).expect("Spur");
    let (a, e) = (pr.app().arrangement().x_von(0.05), pr.app().arrangement().x_von(7.95));
    pr.ziehen(pos2(a, r.center().y), pos2(e, r.center().y));
    pr.klick_auf("Linksklick-Werkzeug");
    pr.klick_auf("Zeiger");
    let x = pr.app().arrangement().x_von(3.0);
    pr.doppelklick(pos2(x, r.center().y));
    assert!(pr.app().pianoroll().clip.is_some(), "Editor nicht offen");
    let strg_alt = Modifiers { alt: true, ctrl: true, shift: false, mac_cmd: false, command: true };
    let mitte = pr.app().pianoroll().gitter().center();
    pr.h.event(Event::PointerMoved(mitte));
    pr.h.step();
    for _ in 0..4 {
        pr.h.event(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: vec2(0.0, -1.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: strg_alt,
        });
        pr.h.step();
    }
    let t = pr.knopf("Trenner Anschlag");
    pr.ziehen(t, t - vec2(0.0, 70.0));
    pr.klick_auf(STIFT);
    for &(t, a, e) in noten {
        let (p0, p1) = (pr.app().pianoroll().punkt(t, a + 0.02), pr.app().pianoroll().punkt(t, e - 0.02));
        pr.ziehen(p0, p1);
    }
    pr.klick_auf(ZEIGER);
    assert_eq!(pr.midi().noten.len(), noten.len(), "Noten nicht gezeichnet");
    pr
}

// ---------------------------------------------------------------------------------------
// Bereich umschalten
// ---------------------------------------------------------------------------------------

#[test]
fn bereich_umschalten_ueber_das_aufklappfeld() {
    let mut pr = mit_noten(&[(60, 0.0, 1.0)]);
    assert_eq!(pr.wahl(), Wahl::Anschlag, "Standard: Anschlag");
    assert!(pr.app().pianoroll().reglerflaeche().is_none());
    // Aufklappfeld: Anschlag, die Standard-Regler, weitere CCs
    pr.klick_auf(MENUE_TIPP);
    for name in ["Pitchbend", "Modulation (CC 1)", "Sustain (CC 64)", "Expression (CC 11)", "Aftertouch", "Weitere CCs …"] {
        assert!(pr.gibt_es(name), "{name} fehlt im Aufklappfeld");
    }
    assert!(!pr.gibt_es("Im Clip") && pr.midi().regler.is_empty());
    pr.klick_auf("Pitchbend");
    assert_eq!(pr.wahl(), Wahl::Regler(ReglerArt::Pitchbend));
    let fl = pr.app().pianoroll().reglerflaeche().expect("Pitchbend-Bereich");
    assert_eq!(fl.art, ReglerArt::Pitchbend);
    assert!(fl.rect.min.y > pr.app().pianoroll().gitter().max.y, "liegt unter den Noten, wo sonst der Anschlag steht");
    assert!(pr.gibt_es("Pitchbend"), "der Knopf heißt jetzt wie der Bereich");
    // Ziehen im Bereich ändert jetzt keinen Anschlag mehr
    let vorher = pr.midi().noten[0].anschlag;
    let p = ort(&fl, 0.0, 8192);
    pr.ziehen(p + vec2(3.0, -4.0), p + vec2(3.0, 20.0));
    assert_eq!(pr.midi().noten[0].anschlag, vorher);
    // Klick auf den Knopf blendet den Bereich aus und wieder ein
    pr.klick_auf("Pitchbend");
    assert!(pr.app().pianoroll().reglerflaeche().is_none() && pr.app().pianoroll().anschlagspur().is_none());
    pr.klick_auf("Pitchbend");
    assert!(pr.app().pianoroll().reglerflaeche().is_some());
    // ein Punkt im Pitchbend: Beim nächsten Öffnen steht er unter „Im Clip“ zuerst
    pr.klick(ort(&fl, 2.0, 12000));
    assert_eq!(pr.punkte(ReglerArt::Pitchbend).len(), 1);
    pr.klick_auf(MENUE_TIPP);
    pr.h.step();
    let y = |pr: &mut Pr, name: &str| pr.knopf(name).y;
    assert!(y(&mut pr, "Pitchbend") < y(&mut pr, "Modulation (CC 1)"), "vorhandene Regler zuerst");
    // weitere CCs: Liste aller Controller
    pr.klick_auf("Weitere CCs …");
    assert!(pr.gibt_es("Breath (CC 2)") && pr.gibt_es("‹ Zurück"));
    pr.klick_auf("CC 3");
    assert_eq!(pr.wahl(), Wahl::Regler(ReglerArt::Cc(3)));
    // zurück zum Anschlag: die Balken lassen sich wieder ziehen
    pr.klick_auf(MENUE_TIPP);
    pr.klick_auf("Anschlag");
    assert_eq!(pr.wahl(), Wahl::Anschlag);
    let sp = pr.app().pianoroll().anschlagspur().expect("Anschlag-Spur");
    let n = pr.midi().noten[0];
    let von = sp.spitze(&n) + vec2(3.0, 0.0);
    pr.ziehen(von, pos2(von.x, sp.y(60)));
    assert!((pr.midi().noten[0].anschlag as i32 - 60).abs() <= 2);
    assert_eq!(pr.punkte(ReglerArt::Pitchbend).len(), 1, "Pitchbend bleibt unberührt");
}

// ---------------------------------------------------------------------------------------
// Punkte setzen, ziehen, löschen, Rückgängig
// ---------------------------------------------------------------------------------------

#[test]
fn punkte_mit_der_maus_setzen_ziehen_loeschen() {
    let mut pr = mit_noten(&[(60, 0.0, 1.0)]);
    let fl = pr.bereich("Modulation (CC 1)");
    let tol = stufe(&fl);
    let art = ReglerArt::MODULATION;
    // Klick setzt einen Punkt, eingerastet auf 1/16
    pr.klick(ort(&fl, 1.0, 100));
    pr.klick(ort(&fl, 2.03, 30));
    assert!(nah(&pr.punkte(art), &[(1.0, 100), (2.0, 30)], tol), "{:?}", pr.punkte(art));
    assert_eq!(pr.app().pianoroll().regler.auswahl, vec![1], "der neue Punkt ist gewählt");
    assert!(pr.app().pianoroll().auswahl.is_empty(), "die Note ist nicht mehr gewählt");
    // ersten Punkt nach (1,5; 60) ziehen
    pr.ziehen(ort(&fl, 1.0, 100), ort(&fl, 1.5, 60));
    assert!(nah(&pr.punkte(art), &[(1.5, 60), (2.0, 30)], tol + 1), "{:?}", pr.punkte(art));
    // über den zweiten hinaus: Reihenfolge bleibt nach Zeit
    pr.ziehen(ort(&fl, 1.5, 60), ort(&fl, 3.0, 60));
    assert!(nah(&pr.punkte(art), &[(2.0, 30), (3.0, 60)], tol + 2), "{:?}", pr.punkte(art));
    // Rückgängig: je Ziehen ein Schritt
    pr.taste(Key::Z, strg());
    assert!(nah(&pr.punkte(art), &[(1.5, 60), (2.0, 30)], tol + 1), "{:?}", pr.punkte(art));
    pr.taste(Key::Z, strg());
    assert!(nah(&pr.punkte(art), &[(1.0, 100), (2.0, 30)], tol), "{:?}", pr.punkte(art));
    // Umschalt-Klick wählt dazu, Ziehen verschiebt beide um gleich viel
    pr.klick(ort(&fl, 1.0, 100));
    pr.klick_mit(ort(&fl, 2.0, 30), Modifiers::SHIFT);
    assert_eq!(pr.app().pianoroll().regler.auswahl.len(), 2);
    pr.ziehen(ort(&fl, 2.0, 30), ort(&fl, 2.5, 50));
    assert!(nah(&pr.punkte(art), &[(1.5, 120), (2.5, 50)], tol + 2), "{:?}", pr.punkte(art));
    pr.taste(Key::Z, strg());
    // Doppelklick löscht einen Punkt
    pr.doppelklick(ort(&fl, 2.0, 30));
    assert!(nah(&pr.punkte(art), &[(1.0, 100)], tol), "{:?}", pr.punkte(art));
    // Entf löscht die Auswahl; die leere Spur verschwindet aus dem Clip, die Note bleibt
    pr.klick(ort(&fl, 1.0, 100));
    pr.taste(Key::Delete, Modifiers::NONE);
    assert!(pr.midi().regler.is_empty());
    assert_eq!(pr.midi().noten.len(), 1);
    pr.taste(Key::Z, strg());
    assert!(nah(&pr.punkte(art), &[(1.0, 100)], tol));
    // Gummiband wählt Punkte, Esc hebt auf
    pr.klick(ort(&fl, 3.0, 64));
    pr.taste(Key::Escape, Modifiers::NONE);
    assert!(pr.app().pianoroll().regler.auswahl.is_empty());
    pr.ziehen(pos2(fl.x(0.5), fl.rect.min.y + 1.0), pos2(fl.x(3.5), fl.rect.max.y - 1.0));
    assert_eq!(pr.app().pianoroll().regler.auswahl.len(), 2, "Gummiband");
    assert_eq!(pr.punkte(art).len(), 2, "Gummiband setzt keinen Punkt");
    // Alt+Umschalt hebt das Einrasten auf
    pr.taste(Key::Escape, Modifiers::NONE);
    pr.klick_mit(ort(&fl, 5.1, 64), Modifiers::ALT | Modifiers::SHIFT);
    assert_eq!(pr.punkte(art).len(), 2, "Umschalt-Klick ins Leere setzt nichts");
    let frei = pr.punkte(art);
    pr.h.event(Event::ModifiersChanged(Modifiers::ALT | Modifiers::SHIFT));
    pr.ziehen(ort(&fl, 3.0, 64), ort(&fl, 3.1, 64));
    pr.h.event(Event::ModifiersChanged(Modifiers::NONE));
    pr.schritte(2);
    let p = pr.punkte(art);
    assert!((p[1].0 - 3.1).abs() < 0.03 && (p[1].0 - 3.0).abs() > 0.03, "frei gezogen: {frei:?} → {p:?}");
}

#[test]
fn pitchbend_um_die_mitte_und_sustain_als_schalter() {
    let mut pr = mit_noten(&[(60, 0.0, 1.0)]);
    let fl = pr.bereich("Pitchbend");
    pr.klick(pos2(fl.x(1.0), fl.rect.min.y));
    pr.klick(pos2(fl.x(2.0), fl.rect.center().y));
    pr.klick(pos2(fl.x(3.0), fl.rect.max.y));
    let p = pr.punkte(ReglerArt::Pitchbend);
    assert_eq!(p.len(), 3);
    assert_eq!((p[0].1, p[2].1), (16383, 0), "ganz oben und ganz unten: voller 14-Bit-Bereich");
    assert!((p[1].1 as i32 - 8192).abs() <= stufe(&fl), "Mitte: {}", p[1].1);
    // Sustain: obere Hälfte an, untere aus
    let fl = pr.bereich("Sustain (CC 64)");
    pr.klick(ort(&fl, 1.0, 100));
    pr.klick(ort(&fl, 2.5, 20));
    assert_eq!(pr.punkte(ReglerArt::SUSTAIN), vec![(1.0, 127), (2.5, 0)]);
    // den „aus“-Punkt nach oben ziehen: an
    pr.ziehen(ort(&fl, 2.5, 0), ort(&fl, 2.5, 120));
    assert_eq!(pr.punkte(ReglerArt::SUSTAIN), vec![(1.0, 127), (2.5, 127)]);
}

// ---------------------------------------------------------------------------------------
// Stift
// ---------------------------------------------------------------------------------------

#[test]
fn stift_zeichnet_linie_und_pedal() {
    let mut pr = mit_noten(&[(60, 0.0, 1.0)]);
    let fl = pr.bereich("Modulation (CC 1)");
    let tol = stufe(&fl) + 2;
    pr.klick(ort(&fl, 1.0, 5));
    pr.klick(ort(&fl, 6.0, 5));
    pr.klick_auf(STIFT);
    // Linie von (0,5; 20) über (1,5; 110) nach (2,5; 40): Punkte auf jedem Sechzehntel, die
    // alten Punkte im Bereich sind ersetzt
    pr.ziehen_ueber(&[ort(&fl, 0.5, 20), ort(&fl, 1.5, 110), ort(&fl, 2.5, 40)]);
    let p = pr.punkte(ReglerArt::MODULATION);
    assert_eq!(p.len(), 9 + 1, "0,5 bis 2,5 in Sechzehnteln und der Punkt bei 6: {p:?}");
    assert!(p[..9].iter().enumerate().all(|(i, q)| (q.0 - (0.5 + i as f64 * 0.25)).abs() < 1e-9), "{p:?}");
    assert!(p[..5].windows(2).all(|w| w[1].1 > w[0].1) && p[4..9].windows(2).all(|w| w[1].1 < w[0].1), "auf und ab: {p:?}");
    assert!((p[0].1 as i32 - 20).abs() <= tol && (p[4].1 as i32 - 110).abs() <= tol && (p[8].1 as i32 - 40).abs() <= tol, "{p:?}");
    assert_eq!(p[9].0, 6.0);
    // ein Schritt im Verlauf
    pr.taste(Key::Z, strg());
    assert_eq!(pr.punkte(ReglerArt::MODULATION).len(), 2);
    // Klick mit dem Stift setzt einen Punkt
    pr.klick(ort(&fl, 4.0, 64));
    assert_eq!(pr.punkte(ReglerArt::MODULATION).len(), 3);
    // Sustain: oben entlangziehen = Pedal unten; am Ende nach unten = Pedal los
    let fl = pr.bereich("Sustain (CC 64)");
    pr.ziehen(ort(&fl, 1.0, 110), ort(&fl, 3.0, 110));
    assert_eq!(pr.punkte(ReglerArt::SUSTAIN), vec![(1.0, 127)], "nur der Wechsel bleibt als Punkt");
    pr.ziehen(ort(&fl, 3.0, 110), ort(&fl, 3.0, 10));
    assert_eq!(pr.punkte(ReglerArt::SUSTAIN), vec![(1.0, 127), (3.0, 0)]);
}

// ---------------------------------------------------------------------------------------
// Kopieren mit den Noten
// ---------------------------------------------------------------------------------------

#[test]
fn kopieren_ausschneiden_und_duplizieren_mit_den_noten() {
    let mut pr = mit_noten(&[(60, 1.0, 2.0)]);
    let fl = pr.bereich("Modulation (CC 1)");
    let tol = stufe(&fl);
    let art = ReglerArt::MODULATION;
    pr.klick(ort(&fl, 2.0, 100));
    pr.klick(ort(&fl, 3.0, 40));
    // beide Punkte und die Note wählen (Umschalt), kopieren, am Playhead (Anfang) einfügen
    pr.klick(ort(&fl, 2.0, 100));
    pr.klick_mit(ort(&fl, 3.0, 40), Modifiers::SHIFT);
    let n = pr.app().pianoroll().punkt(60, 1.5);
    pr.klick_mit(n, Modifiers::SHIFT);
    assert_eq!((pr.app().pianoroll().auswahl.len(), pr.app().pianoroll().regler.auswahl.len()), (1, 2));
    pr.taste(Key::C, strg());
    pr.taste(Key::V, strg());
    let noten = pr.midi().noten;
    assert!(noten.iter().any(|x| x.start.abs() < 1e-9), "Note am Playhead: {noten:?}");
    // die Punkte halten ihren Abstand zur Note (einen Schlag dahinter); der alte Punkt bei 2 ist ersetzt
    assert!(nah(&pr.punkte(art), &[(1.0, 100), (2.0, 40), (3.0, 40)], tol), "{:?}", pr.punkte(art));
    pr.taste(Key::Z, strg());
    assert!(nah(&pr.punkte(art), &[(2.0, 100), (3.0, 40)], tol));
    assert_eq!(pr.midi().noten.len(), 1);
    // Strg+X schneidet Punkte aus (ohne Noten), Strg+V bringt sie am Playhead zurück
    pr.klick(ort(&fl, 3.0, 40));
    pr.taste(Key::X, strg());
    assert!(nah(&pr.punkte(art), &[(2.0, 100)], tol));
    assert_eq!(pr.midi().noten.len(), 1, "die Note bleibt");
    pr.taste(Key::V, strg());
    assert!(nah(&pr.punkte(art), &[(0.0, 40), (2.0, 100)], tol), "{:?}", pr.punkte(art));
    assert_eq!(pr.midi().noten.len(), 1, "keine alte Note mit eingefügt");
    // Duplizieren (Strg+R): Note und gewählter Punkt wandern gemeinsam hinter die Auswahl
    pr.klick(ort(&fl, 2.0, 100));
    pr.klick_mit(n, Modifiers::SHIFT);
    pr.taste(Key::R, strg());
    let noten = pr.midi().noten;
    assert!(noten.iter().any(|x| (x.start - 2.0).abs() < 1e-9), "Kopie der Note bei 2: {noten:?}");
    assert!(nah(&pr.punkte(art), &[(0.0, 40), (2.0, 100), (3.0, 100)], tol), "{:?}", pr.punkte(art));
    // Klick auf eine Note ohne Umschalt hebt die Punkt-Auswahl auf: Entf löscht nur die Note
    pr.klick(n);
    assert!(pr.app().pianoroll().regler.auswahl.is_empty());
    pr.taste(Key::Delete, Modifiers::NONE);
    assert_eq!(pr.punkte(art).len(), 3);
    assert_eq!(pr.midi().noten.len(), 1);
    // Quantisieren (Q) lässt die Regler stehen
    let vorher = pr.punkte(art);
    pr.taste(Key::A, strg());
    pr.taste(Key::Q, Modifiers::NONE);
    assert_eq!(pr.punkte(art), vorher);
}

// ---------------------------------------------------------------------------------------
// Clips: teilen, kleben, Aufnahme
// ---------------------------------------------------------------------------------------

fn bahn(art: ReglerArt, punkte: &[(f64, u16)]) -> ReglerSpur {
    ReglerSpur { art, kanal: 0, punkte: punkte.iter().map(|&(zeit, wert)| ReglerPunkt { zeit, wert }).collect() }
}

fn note(ton: u8, start: f64, laenge: f64) -> Note {
    Note { tonhoehe: ton, start, laenge, anschlag: 127, kanal: 0, stumm: false }
}

fn regler_von(p: &Projekt, clip: &str, art: ReglerArt) -> Vec<(f64, u16)> {
    match &b::clip(p, clip).unwrap().inhalt {
        ClipInhalt::Midi(m) => m.regler_spur(art).map(|r| r.punkte.iter().map(|p| (p.zeit, p.wert)).collect()).unwrap_or_default(),
        _ => panic!(),
    }
}

#[test]
fn teilen_kleben_und_aufnahme_behalten_die_regler() {
    let mut p = Projekt::neu("T", 120.0);
    let regler = vec![bahn(ReglerArt::Pitchbend, &[(0.0, 8192), (4.0, 12192)]), bahn(ReglerArt::SUSTAIN, &[(1.0, 127), (3.0, 0)])];
    let id = p.spur_hinzufuegen("M", SpurArt::Midi).clip_hinzufuegen("C", 4.0, 4.0, ClipInhalt::Midi(MidiClip { noten: vec![note(60, 0.5, 1.0), note(62, 2.5, 1.0)], regler, ..Default::default() })).id.clone();
    let original = p.clone();
    // teilen bei Schlag 6 (Mitte): beide Teile tragen ihre Regler
    let rechts = b::clip_teilen(&mut p, &id, 6.0).expect("geteilt");
    assert_eq!(regler_von(&p, &id, ReglerArt::Pitchbend), vec![(0.0, 8192), (2.0, 10192)]);
    assert_eq!(regler_von(&p, &rechts, ReglerArt::Pitchbend), vec![(0.0, 10192), (2.0, 12192)]);
    assert_eq!(regler_von(&p, &id, ReglerArt::SUSTAIN), vec![(1.0, 127)]);
    assert_eq!(regler_von(&p, &rechts, ReglerArt::SUSTAIN), vec![(0.0, 127), (1.0, 0)]);
    // wieder kleben: ein Clip, der wie das Original klingt
    let geklebt = osynth::arrangement::werkzeuge::kleben(&mut p, &[id.clone(), rechts]);
    assert_eq!(geklebt.neu.len(), 1);
    let neu = &geklebt.neu[0];
    assert_eq!(regler_von(&p, neu, ReglerArt::Pitchbend), vec![(0.0, 8192), (4.0, 12192), (4.0, 8192)], "Linie durchgehend, am Ende zurück in die Mitte");
    assert_eq!(regler_von(&p, neu, ReglerArt::SUSTAIN), vec![(1.0, 127), (3.0, 0)]);
    let ClipInhalt::Midi(m) = &b::clip(&p, neu).unwrap().inhalt else { panic!() };
    assert_eq!(m.noten.len(), 2);
    // Anfang kürzen und wieder aufziehen: nichts geht verloren
    let mut q = original.clone();
    let c = b::clip_mut(&mut q, &id).unwrap();
    b::anfang_setzen(c, 6.0, 120.0);
    b::anfang_setzen(c, 4.0, 120.0);
    assert_eq!(q, original);
    // Aufnahme übernehmen: Noten und Regler landen im Clip, auch ein Take nur mit Reglern
    let spur = p.spuren[0].id.clone();
    let mut lauf = Vec::new();
    osynth::app::midi_aufnahme_uebernehmen(&mut p, &spur, vec![note(60, 0.0, 1.0)], vec![bahn(ReglerArt::MODULATION, &[(0.5, 90)])], 16.0, &mut lauf);
    osynth::app::midi_aufnahme_uebernehmen(&mut p, &spur, Vec::new(), vec![bahn(ReglerArt::SUSTAIN, &[(0.0, 127), (5.5, 0)])], 32.0, &mut Vec::new());
    assert_eq!(regler_von(&p, &lauf[0], ReglerArt::MODULATION), vec![(0.5, 90)]);
    let nur = p.spuren[0].clips.last().unwrap();
    assert_eq!((nur.position, nur.laenge), (32.0, 8.0), "Länge auf ganze Takte, auch nur mit Reglern");
}

// ---------------------------------------------------------------------------------------
// Speichern → Neu-Öffnen → Export
// ---------------------------------------------------------------------------------------

fn testplugin() -> String {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let ok = std::process::Command::new(cargo).args(["build", "-p", "osynth-testplugin", "-p", "osynth-plugin-worker"]).current_dir(env!("CARGO_MANIFEST_DIR")).status().expect("cargo").success();
    assert!(ok, "Test-Plugin oder Worker ließ sich nicht bauen");
    assert!(osynth_plugin_host::worker::worker_binary().exists(), "osynth-plugin-worker fehlt");
    let so = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/libosynth_testplugin.so");
    so.canonicalize().expect("libosynth_testplugin.so").to_string_lossy().to_string()
}

fn wav(pfad: &std::path::Path) -> Vec<f32> {
    hound::WavReader::open(pfad).unwrap().samples::<f32>().map(|s| s.unwrap()).collect()
}

#[test]
fn speichern_neu_oeffnen_und_export_klingen_gleich() {
    let tmp = tempfile::tempdir().unwrap();
    let ordner = tmp.path().join("Reglertest");
    let mut s = Sitzung::neu(&ordner, "Reglertest").unwrap();
    s.projekt.tempo = 120.0;
    let spur = s.projekt.spur_hinzufuegen("Synth", SpurArt::Midi);
    let g = spur.kanal.plugin_hinzufuegen(PluginFormat::Clap, &testplugin(), "osynth.test.regler-synth", "Regler-Synth");
    g.instrument = true;
    let regler = vec![
        bahn(ReglerArt::Pitchbend, &[(0.0, 8192), (1.0, 12000), (2.0, 4000), (3.0, 8192)]),
        bahn(ReglerArt::SUSTAIN, &[(0.25, 127), (1.75, 0), (2.5, 127)]),
        bahn(ReglerArt::EXPRESSION, &[(0.0, 127), (2.0, 60), (3.5, 110)]),
    ];
    spur.clip_hinzufuegen("Clip", 0.5, 4.0, ClipInhalt::Midi(MidiClip { noten: vec![note(57, 0.0, 1.0), note(64, 0.5, 0.75), note(69, 2.0, 1.5)], regler, ..Default::default() }));
    let export = |s: &Sitzung, name: &str| -> Vec<f32> {
        let ziel = tmp.path().join(name);
        let e = Export { ziel: ziel.clone(), bereich: Some((0.0, 6.0)), abtastrate: 48000, bits: 32, ausklang_s: 0.0 };
        Engine::exportieren(&s.projekt, &*s.sample_quelle(), &e, &mut |_| {}).unwrap();
        wav(&ziel)
    };
    let vorher = export(&s, "vorher.wav");
    assert!(vorher.iter().any(|x| x.abs() > 0.05), "es klingt etwas");
    // sichern (Version), Sitzung schließen, neu öffnen
    let projekt = s.projekt.clone();
    assert!(s.speichern(None).unwrap().is_some(), "Version angelegt");
    drop(s);
    let t = Sitzung::oeffnen(&ordner).unwrap();
    assert_eq!(t.projekt, projekt, "Regler kommen unverändert zurück");
    let nachher = export(&t, "nachher.wav");
    assert!(nachher == vorher, "nach Neu-Öffnen klingt der Export anders");
    // Gegenprobe: ohne Regler klingt es anders
    let mut u = t;
    if let ClipInhalt::Midi(m) = &mut u.projekt.spuren[0].clips[0].inhalt {
        m.regler.clear();
    }
    assert!(export(&u, "ohne.wav") != vorher);
}
