//! Prüfdurchgang 1.12.2026 (Auftrag 0280): Zufallsbedienung der echten App. Ein Projekt mit
//! allen neuen Funktionen, dann Maus und Tastatur kreuz und quer: klicken, doppelklicken,
//! rechtsklicken, ziehen, Mausrad, Kürzel, Text, Kopieren und Einfügen, auf alles, was die
//! Oberfläche anbietet.
//!
//! Geprüft wird, was immer gelten muss: kein Absturz, das Projekt bleibt schreib- und lesbar,
//! Rückgängig und Wiederholen führen zum selben Stand zurück, und nach Sichern, Beenden und
//! Neustart steht das Projekt unverändert da.
//!
//! Läuft im Sandkasten (kein Dateidialog, keine fremden Plugins, kein Ton). Startwert für einen
//! einzelnen Lauf: `OSYNTH_PRUEF_SAAT=7`, ein Bereich: `OSYNTH_PRUEF_SAAT=5-40`; Länge:
//! `OSYNTH_PRUEF_SCHRITTE=3000`.
mod pruefhilfe;
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::kittest::{Queryable, by};
use osynth_modell::Projekt;
use pruefhilfe::*;

struct Zufall(u64);

impl Zufall {
    fn roh(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn n(&mut self, m: usize) -> usize {
        (self.roh() % m.max(1) as u64) as usize
    }
    fn f(&mut self) -> f32 {
        (self.roh() >> 40) as f32 / (1u64 << 24) as f32
    }
}

const TASTEN: &[Key] = &[
    Key::Space, Key::A, Key::G, Key::T, Key::C, Key::K, Key::X, Key::P, Key::Z, Key::Q, Key::N, Key::R, Key::S, Key::B, Key::D, Key::V, Key::W, Key::U, Key::E, Key::M,
    Key::Delete, Key::Backspace, Key::Enter, Key::Escape, Key::Tab, Key::Comma, Key::Period,
    Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight, Key::Num1, Key::Num2, Key::Num3, Key::Num5, Key::Num9, Key::Num0, Key::Minus, Key::Plus, Key::Home, Key::End,
];

fn mods(z: &mut Zufall) -> Modifiers {
    match z.n(10) {
        0 => STRG,
        1 => Modifiers::SHIFT,
        2 => Modifiers::ALT,
        3 => STRG_UMSCHALT,
        4 => Modifiers { alt: true, shift: true, ..Modifiers::NONE },
        5 => Modifiers { alt: true, ..STRG },
        _ => Modifiers::NONE,
    }
}

/// Eine Stelle im Fenster: meist auf etwas Bedienbarem, sonst irgendwo.
fn stelle(z: &mut Zufall, a: &mut Pr) -> Pos2 {
    if z.n(3) > 0 {
        let rechtecke: Vec<Rect> = a.h.query_all(by().predicate(|n| n.raw_bounds().is_some())).map(|n| n.rect()).filter(|r| r.width() > 2.0 && r.height() > 2.0 && r.width() < 1900.0).collect();
        if !rechtecke.is_empty() {
            let r = rechtecke[z.n(rechtecke.len())];
            return pos2(r.min.x + r.width() * z.f(), r.min.y + r.height() * z.f());
        }
    }
    pos2(z.f() * 1920.0, z.f() * 1080.0)
}

fn taste(a: &mut Pr, key: Key, m: Modifiers, wiederholt: bool) {
    // wie egui-winit: die Modifier stehen auch in der Eingabe selbst
    a.h.event(Event::ModifiersChanged(m));
    a.h.event(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: m });
    a.h.step();
    if wiederholt {
        for _ in 0..3 {
            a.h.event(Event::Key { key, physical_key: None, pressed: true, repeat: true, modifiers: m });
            a.h.step();
        }
    }
    a.h.event(Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: m });
    a.h.event(Event::ModifiersChanged(Modifiers::NONE));
    a.h.step();
}

fn maus(a: &mut Pr, p: Pos2, knopf: PointerButton, an: bool, m: Modifiers) {
    a.h.event(Event::ModifiersChanged(if an { m } else { Modifiers::NONE }));
    a.h.event(Event::PointerMoved(p));
    a.h.event(Event::PointerButton { pos: p, button: knopf, pressed: an, modifiers: m });
    a.h.step();
}

/// Ein Zufallsschritt. Liefert, was getan wurde.
fn schritt(z: &mut Zufall, a: &mut Pr) -> String {
    let p = stelle(z, a);
    match z.n(20) {
        0..=4 => {
            let m = mods(z);
            maus(a, p, PointerButton::Primary, true, m);
            maus(a, p, PointerButton::Primary, false, m);
            format!("Klick {p:?} {m:?}")
        }
        5 | 6 => {
            for _ in 0..2 {
                maus(a, p, PointerButton::Primary, true, Modifiers::NONE);
                maus(a, p, PointerButton::Primary, false, Modifiers::NONE);
            }
            format!("Doppelklick {p:?}")
        }
        7 | 8 => {
            maus(a, p, PointerButton::Secondary, true, Modifiers::NONE);
            maus(a, p, PointerButton::Secondary, false, Modifiers::NONE);
            format!("Rechtsklick {p:?}")
        }
        9..=12 => {
            let m = mods(z);
            let q = if z.n(2) == 0 { stelle(z, a) } else { pos2((p.x + (z.f() - 0.5) * 400.0).clamp(0.0, 1919.0), (p.y + (z.f() - 0.5) * 200.0).clamp(0.0, 1079.0)) };
            let knopf = if z.n(8) == 0 { PointerButton::Secondary } else { PointerButton::Primary };
            maus(a, p, knopf, true, m);
            let n = 2 + z.n(5);
            for i in 1..=n {
                a.h.event(Event::PointerMoved(p + (q - p) * (i as f32 / n as f32)));
                a.h.step();
            }
            // manchmal mitten im Ziehen eine Taste (Esc, Entf, Strg+Z)
            if z.n(6) == 0 {
                let k = [Key::Escape, Key::Delete, Key::Z, Key::Space][z.n(4)];
                taste(a, k, if k == Key::Z { STRG } else { Modifiers::NONE }, false);
            }
            maus(a, q, knopf, false, m);
            format!("Ziehen {p:?} nach {q:?} {m:?}")
        }
        13..=16 => {
            let k = TASTEN[z.n(TASTEN.len())];
            let m = mods(z);
            // Strg+C/X/V kommen von egui-winit als eigene Ereignisse
            if m == STRG && matches!(k, Key::C | Key::X | Key::V) {
                a.h.event(match k {
                    Key::C => Event::Copy,
                    Key::X => Event::Cut,
                    _ => Event::Paste("OSYNTH".into()),
                });
                a.h.step();
                return format!("Zwischenablage {k:?}");
            }
            let wiederholt = z.n(8) == 0;
            taste(a, k, m, wiederholt);
            format!("Taste {k:?} {m:?}{}", if wiederholt { " gehalten" } else { "" })
        }
        17 => {
            let m = mods(z);
            let delta = vec2(if z.n(4) == 0 { (z.f() - 0.5) * 6.0 } else { 0.0 }, (z.f() - 0.5) * 8.0);
            a.h.event(Event::ModifiersChanged(m));
            a.h.event(Event::PointerMoved(p));
            a.h.event(Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: m });
            a.h.event(Event::ModifiersChanged(Modifiers::NONE));
            a.h.step();
            format!("Mausrad {p:?} {delta:?} {m:?}")
        }
        18 => {
            let t = ["7", "-3", "250", "abc", "1.5", "0", "999999", "-", "ä"][z.n(9)];
            a.h.event(Event::Text(t.into()));
            a.h.step();
            if z.n(2) == 0 {
                taste(a, Key::Enter, Modifiers::NONE, false);
            }
            format!("Text „{t}“")
        }
        _ => {
            a.h.event(Event::PointerMoved(p));
            a.schritte(1 + z.n(4));
            format!("Zeiger {p:?}")
        }
    }
}

/// Was sich zwischen zwei Projekten unterscheidet (Zeilen der Projektdatei, mit Umgebung).
fn unterschied(soll: &Projekt, ist: &Projekt) -> String {
    let (x, y) = (soll.als_json(), ist.als_json());
    let (x, y): (Vec<&str>, Vec<&str>) = (x.lines().collect(), y.lines().collect());
    let vorn = x.iter().zip(&y).take_while(|(a, b)| a == b).count();
    let hinten = x.iter().rev().zip(y.iter().rev()).take_while(|(a, b)| a == b).count().min(x.len().min(y.len()) - vorn.min(x.len().min(y.len())));
    let zeigen = |v: &[&str]| v[vorn.saturating_sub(6)..(v.len() - hinten).min(vorn + 14).max(vorn)].iter().map(|z| z.trim_end().to_string()).collect::<Vec<_>>().join("\n");
    format!("{} gegen {} Zeilen, erste Abweichung in Zeile {}\nvorher:\n{}\nnachher:\n{}", x.len(), y.len(), vorn + 1, zeigen(&x), zeigen(&y))
}

fn lesbar(p: &Projekt, wo: &str) {
    let json = p.als_json();
    let zurueck = Projekt::aus_json(&json).unwrap_or_else(|e| panic!("{wo}: Projekt nicht lesbar: {e}"));
    assert!(zurueck == *p, "{wo}: Projekt kommt verändert aus der Datei zurück");
}

fn saaten() -> Vec<u64> {
    let Ok(text) = std::env::var("OSYNTH_PRUEF_SAAT") else { return (1..=3).collect() };
    match text.split_once('-') {
        Some((a, b)) => (a.parse().expect("Saat")..=b.parse().expect("Saat")).collect(),
        None => vec![text.parse().expect("Saat")],
    }
}

fn lauf(saat: u64, schritte: usize, protokoll: &mut Vec<String>) {
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    reich(&mut a, None);
    a.sichern();
    let mut z = Zufall(saat);
    // je Lauf andere Ansichten offen
    for k in [Key::A, Key::G, Key::P, Key::X] {
        if z.n(2) == 0 {
            a.taste(k, Modifiers::NONE);
        }
    }
    let mut neustarts = 0;
    for i in 0..schritte {
        let was = schritt(&mut z, &mut a);
        protokoll.push(format!("{i}: {was}"));
        if i % 50 == 49 {
            lesbar(a.projekt(), &format!("Saat {saat}, Schritt {i}"));
        }
        // der Affe hat beendet (Strg+Q oder Menü): neu starten, das Projekt muss wieder da sein
        if a.app().darf_schliessen() {
            let vorher = a.projekt().clone();
            let wurzel = a.wurzel.clone();
            drop(a);
            a = starten(&wurzel);
            assert!(a.app().sitzung().wiederherstellbar().is_none(), "Saat {saat}, Schritt {i}: nach dem Beenden fragt OSYNTH nach einer Autosicherung");
            assert!(*a.projekt() == vorher, "Saat {saat}, Schritt {i}: nach Beenden und Neustart ist das Projekt anders\n{}", unterschied(&vorher, a.projekt()));
            neustarts += 1;
            protokoll.push(format!("{i}: neu gestartet"));
        }
    }
    // Maus loslassen, Menüs und Eingaben schließen
    a.h.event(Event::PointerButton { pos: pos2(5.0, 500.0), button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    a.h.event(Event::ModifiersChanged(Modifiers::NONE));
    a.schritte(2);
    for _ in 0..3 {
        a.taste(Key::Escape, Modifiers::NONE);
    }
    a.warten(0.3);
    protokoll.push("Ende der Zufallsschritte".into());
    if a.app().status().spielt {
        a.taste(Key::Space, Modifiers::NONE);
        a.warten(0.3);
    }
    lesbar(a.projekt(), &format!("Saat {saat}, Ende"));

    // Rückgängig bis zum Anschlag, dann Wiederholen: Schritt für Schritt dieselben Stände
    // zurück. `kette[i]` = Stand nach i × Rückgängig.
    let mut kette = vec![a.projekt().clone()];
    for _ in 0..400 {
        a.taste(Key::Z, STRG);
        if a.projekt() == kette.last().unwrap() {
            break;
        }
        kette.push(a.projekt().clone());
        lesbar(a.projekt(), &format!("Saat {saat}, {} × Rückgängig", kette.len() - 1));
        // ein Stand aus dem Verlauf bleibt stehen: Nichts darf ihn von selbst weiter verändern
        // (sonst entsteht ein neuer Schritt, und Wiederholen ist weg)
        a.schritte(3);
        assert!(a.projekt() == kette.last().unwrap(), "Saat {saat}: nach {} × Rückgängig ändert sich das Projekt von selbst\n{}", kette.len() - 1, unterschied(kette.last().unwrap(), a.projekt()));
    }
    let zurueck = kette.len() - 1;
    protokoll.push(format!("{zurueck} × Rückgängig"));
    for j in 1..=zurueck {
        a.taste(Key::Z, STRG_UMSCHALT);
        let soll = &kette[zurueck - j];
        if a.projekt() != soll {
            // Woran liegt es: am Verlauf oder daran, dass die Taste nicht ankommt?
            let tippt = a.h.ctx.text_edit_focused();
            let menue = egui::Popup::is_any_open(&a.h.ctx);
            let dialog = a.app().einstellungen_dialog();
            eprintln!("Saat {saat}: Wiederholen wirkt nicht. Texteingabe hat den Fokus: {tippt}, Menü offen: {menue}, Einstellungen offen: {dialog:?}, eigene Kürzel: {:?}", a.app().einstellungen().kuerzel);
            a.klick(pos2(5.0, 500.0));
            a.taste(Key::Escape, Modifiers::NONE);
            a.taste(Key::Z, STRG_UMSCHALT);
            eprintln!("Saat {saat}: zweiter Versuch nach Klick ins Leere und Esc: {}", if a.projekt() == soll { "wirkt" } else { "wirkt nicht" });
        }
        assert!(a.projekt() == soll, "Saat {saat}: nach {zurueck} × Rückgängig bringt das {j}. Wiederholen nicht den Stand von vorher zurück{}\n{}", if *a.projekt() == kette[zurueck - j + 1] { " (es ändert nichts)" } else { "" }, unterschied(soll, a.projekt()));
    }

    // Sichern, Beenden, Neustart
    if a.app().sitzung().ungespeichert() {
        a.taste(Key::S, STRG);
        a.bis(10.0, "Sichern", |x| !x.sitzung().ungespeichert());
    }
    let stand = a.projekt().clone();
    let wurzel = a.beenden();
    let a = starten(&wurzel);
    assert!(*a.projekt() == stand, "Saat {saat}: nach Sichern, Beenden und Neustart ist das Projekt anders\n{}", unterschied(&stand, a.projekt()));
    eprintln!("Saat {saat}: {schritte} Schritte, {neustarts} Neustarts, {zurueck} Rückgängig-Schritte, {} Spuren, {} Clips", stand.spuren.len(), stand.spuren.iter().map(|s| s.clips.len()).sum::<usize>());
}

#[test]
fn zufallsbedienung_ohne_absturz() {
    sandkasten();
    let schritte = std::env::var("OSYNTH_PRUEF_SCHRITTE").ok().and_then(|s| s.parse().ok()).unwrap_or(600);
    for saat in saaten() {
        let mut protokoll = Vec::new();
        let ergebnis = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| lauf(saat, schritte, &mut protokoll)));
        if let Err(e) = ergebnis {
            eprintln!("Saat {saat}: letzte Schritte vor dem Fehler:\n{}", protokoll[protokoll.len().saturating_sub(25)..].join("\n"));
            std::panic::resume_unwind(e);
        }
    }
}
