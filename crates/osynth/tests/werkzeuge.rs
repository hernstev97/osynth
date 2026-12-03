//! OSY-54 Werkzeuge wie in Logic: zwei Werkzeugmenüs (Linksklick, Strg+Klick), T-Menü, rechte
//! Maustaste als drittes Werkzeug, Marquee mit allen Abläufen, Kleben, Stumm, Zoom, Blende,
//! Solo, Einrasten aufheben mit Alt+Umschalt. Echte App, Engine ohne Audio-Gerät, nie hörbar.
mod hilfe;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::kittest::Queryable;
use hilfe::{Probe, STRG, app};
use osynth::arrangement::Werkzeug;
use osynth_modell::{AudioClip, Clip, ClipInhalt, MidiClip, Note, SpurArt};

const ALT_UMSCHALT: Modifiers = Modifiers { alt: true, shift: true, ..Modifiers::NONE };

/// Druck mit Taste und gedrückten Modifikatoren wie in der echten App (RawInput + Ereignis).
fn druck(a: &mut Probe, p: Pos2, an: bool, mods: Modifiers, taste: PointerButton) {
    a.h.event(Event::ModifiersChanged(mods));
    a.h.event(Event::PointerMoved(p));
    a.h.event(Event::PointerButton { pos: p, button: taste, pressed: an, modifiers: mods });
    a.h.step();
}

fn ziehen_mit(a: &mut Probe, von: Pos2, nach: Pos2, mods: Modifiers, taste: PointerButton) {
    druck(a, von, true, mods, taste);
    for i in 1..=8 {
        a.h.event(Event::PointerMoved(von + (nach - von) * (i as f32 / 8.0)));
        a.h.step();
    }
    druck(a, nach, false, mods, taste);
    a.h.event(Event::ModifiersChanged(Modifiers::NONE));
    a.schritte(3);
}

fn klick_mit(a: &mut Probe, p: Pos2, mods: Modifiers, taste: PointerButton) {
    druck(a, p, true, mods, taste);
    druck(a, p, false, mods, taste);
    a.h.event(Event::ModifiersChanged(Modifiers::NONE));
    a.schritte(3);
}

fn note(start: f64) -> Note {
    Note { tonhoehe: 60, start, laenge: 0.5, anschlag: 100, kanal: 0, stumm: false }
}

/// Drei MIDI-Spuren mit je einem Clip über 0..8 (Noten auf jedem Schlag).
fn drei_spuren() -> Probe {
    let mut a = app();
    for _ in 0..3 {
        a.spur("MIDI-Spur");
    }
    let p = &mut a.h.state_mut().sitzung_mut().projekt;
    for s in &mut p.spuren {
        let noten = (0..8).map(|i| note(i as f64)).collect();
        s.clip_hinzufuegen("Clip", 0.0, 8.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() }));
    }
    a.schritte(3);
    a
}

fn lagen(a: &Probe, s: usize) -> Vec<(f64, f64)> {
    let mut v: Vec<(f64, f64)> = a.app().projekt().spuren[s].clips.iter().map(|c| (c.position, c.laenge)).collect();
    v.sort_by(|x, y| x.0.total_cmp(&y.0));
    v
}

fn clip_id(a: &Probe, s: usize, k: usize) -> String {
    a.app().projekt().spuren[s].clips[k].id.clone()
}

fn clip<'a>(a: &'a Probe, id: &str) -> &'a Clip {
    a.app().projekt().spuren.iter().flat_map(|s| s.clips.iter()).find(|c| c.id == id).expect("Clip")
}

fn marquee(a: &Probe) -> Option<(f64, f64, usize)> {
    a.app().arrangement().marquee().map(|m| (m.a, m.e, m.spuren.len()))
}

// ---------------------------------------------------------------------------------------
// Menüs
// ---------------------------------------------------------------------------------------

#[test]
fn werkzeugmenues_waehlen_links_und_strg() {
    let mut a = app();
    assert_eq!(a.app().arrangement().werkzeug, Werkzeug::Zeiger);
    assert_eq!(a.app().arrangement().werkzeug_strg, Werkzeug::Marquee, "Logic: Cmd-Klick = Marquee");
    a.werkzeug("Schere");
    assert_eq!(a.app().arrangement().werkzeug, Werkzeug::Schere);
    a.strg_werkzeug("Stumm");
    assert_eq!(a.app().arrangement().werkzeug_strg, Werkzeug::Stumm);
    assert_eq!(a.app().arrangement().werkzeug, Werkzeug::Schere, "das Linksklick-Werkzeug bleibt");
    // die Automation-Werkzeuge sind seit OSY-21 frei, Flex seit OSY-55
    a.werkzeug("Automation-Kurve");
    assert_eq!(a.app().arrangement().werkzeug, Werkzeug::AutomationKurve);
    a.werkzeug("Flex");
    assert_eq!(a.app().arrangement().werkzeug, Werkzeug::Flex);
    a.werkzeug("Schere");
    // Buchstabe im offenen Menü (Logic): G = Kleben, ohne dass ein Kürzel auslöst
    a.klick_auf("Linksklick-Werkzeug");
    assert!(a.app().arrangement().werkzeugmenue_offen());
    a.taste(Key::G, Modifiers::NONE);
    assert_eq!(a.app().arrangement().werkzeug, Werkzeug::Kleben);
}

#[test]
fn t_menue_an_der_maus() {
    let mut a = drei_spuren();
    let p = a.in_spur(1, 12.0);
    a.hin(p);
    a.taste(Key::T, Modifiers::NONE);
    assert!(a.app().arrangement().werkzeugmenue_offen(), "T öffnet das Werkzeugmenü");
    let aufnahme_vorher = a.app().status().nimmt_auf;
    // R = Marquee (und nicht Aufnahme)
    a.taste(Key::R, Modifiers::NONE);
    assert_eq!(a.app().arrangement().werkzeug, Werkzeug::Marquee);
    assert!(!a.app().arrangement().werkzeugmenue_offen());
    a.schritte(5);
    assert_eq!(a.app().status().nimmt_auf, aufnahme_vorher, "R im Menü darf nicht aufnehmen");
    // Esc schließt ohne Wahl
    a.taste(Key::T, Modifiers::NONE);
    a.taste(Key::Escape, Modifiers::NONE);
    assert!(!a.app().arrangement().werkzeugmenue_offen());
    assert_eq!(a.app().arrangement().werkzeug, Werkzeug::Marquee);
    // Klick auf einen Eintrag
    a.taste(Key::T, Modifiers::NONE);
    a.klick_auf("Zeiger");
    assert_eq!(a.app().arrangement().werkzeug, Werkzeug::Zeiger);
    assert!(!a.app().arrangement().werkzeugmenue_offen());
}

#[test]
fn strg_klick_benutzt_das_zweite_werkzeug() {
    let mut a = drei_spuren();
    // Strg-Werkzeug Stumm: Strg+Klick schaltet stumm, der normale Klick wählt nur
    a.strg_werkzeug("Stumm");
    let id = clip_id(&a, 0, 0);
    let p = a.in_spur(0, 3.0);
    klick_mit(&mut a, p, STRG, PointerButton::Primary);
    assert!(clip(&a, &id).stumm, "Strg+Klick mit dem Stumm-Werkzeug");
    a.klick(p);
    assert!(clip(&a, &id).stumm, "Linksklick (Zeiger) ändert nichts");
    assert_eq!(a.app().auswahl().clips, vec![id]);
}

#[test]
fn rechte_maustaste_als_drittes_werkzeug() {
    let mut a = drei_spuren();
    // Standard: Kontextmenü
    let p = a.in_spur(0, 3.0);
    a.rechtsklick(p);
    a.wo("Im Editor öffnen");
    a.taste(Key::Escape, Modifiers::NONE);
    a.hin(Pos2::new(5.0, 500.0));
    // Einstellungen › Allgemein › Rechte Maustaste: Werkzeug Stumm
    a.taste(Key::Comma, STRG);
    a.klick_auf("Allgemein");
    a.klick_auf("Rechte Maustaste: Kontextmenü");
    a.klick_auf("Stumm");
    assert_eq!(a.app().einstellungen().rechte_maustaste, Some(Werkzeug::Stumm));
    a.taste(Key::Escape, Modifiers::NONE);
    a.schritte(2);
    let id = clip_id(&a, 0, 0);
    klick_mit(&mut a, p, Modifiers::NONE, PointerButton::Secondary);
    assert!(clip(&a, &id).stumm, "Rechtsklick mit dem Stumm-Werkzeug");
    assert!(a.h.query_all_by_label("Im Editor öffnen").next().is_none(), "kein Kontextmenü");
    // Strg+Rechtsklick öffnet weiter das Kontextmenü
    klick_mit(&mut a, p, STRG, PointerButton::Secondary);
    a.wo("Im Editor öffnen");
    assert!(clip(&a, &id).stumm, "Strg+Rechtsklick ändert nichts am Clip");
}

// ---------------------------------------------------------------------------------------
// Marquee
// ---------------------------------------------------------------------------------------

/// Marquee über drei Spuren von Schlag `a` bis `e` (Marquee als Linksklick-Werkzeug).
fn bereich(a: &mut Probe, von: f64, bis: f64) {
    let (p0, p1) = (a.in_spur(0, von), a.in_spur(2, bis));
    ziehen_mit(a, p0, p1, Modifiers::NONE, PointerButton::Primary);
}

#[test]
fn marquee_ziehen_klick_umschalt_esc() {
    let mut a = drei_spuren();
    a.werkzeug("Marquee");
    // ziehen über drei Spuren, rastet auf 1/16 ein
    let (p0, p1) = (a.in_spur(0, 2.03), a.in_spur(2, 5.96));
    ziehen_mit(&mut a, p0, p1, Modifiers::NONE, PointerButton::Primary);
    assert_eq!(marquee(&a), Some((2.0, 6.0, 3)));
    // Umschalt+Klick erweitert bis Schlag 7
    let p = a.in_spur(1, 7.0);
    klick_mit(&mut a, p, Modifiers::SHIFT, PointerButton::Primary);
    assert_eq!(marquee(&a), Some((2.0, 7.0, 3)));
    // Esc hebt auf
    a.taste(Key::Escape, Modifiers::NONE);
    assert_eq!(marquee(&a), None);
    // Alt+Umschalt: ohne Einrasten
    let (p0, p1) = (a.in_spur(0, 2.03), a.in_spur(1, 5.9));
    ziehen_mit(&mut a, p0, p1, ALT_UMSCHALT, PointerButton::Primary);
    let (x, y, n) = marquee(&a).unwrap();
    assert!((x - 2.0).abs() > 0.01 && (y - 6.0).abs() > 0.01 && n == 2, "frei: {x} {y} {n}");
    // Klick setzt den Startmarker (Logic: Playhead) und hebt den Bereich auf
    let p = a.in_spur(1, 10.0);
    a.klick(p);
    assert_eq!(marquee(&a), None);
    assert!((a.app().startmarker() - 10.0).abs() < 1e-9, "Startmarker {}", a.app().startmarker());
    // Strg+Ziehen mit dem Zeiger ist Marquee (Strg+Klick-Werkzeug)
    a.werkzeug("Zeiger");
    let (p0, p1) = (a.in_spur(0, 1.0), a.in_spur(0, 3.0));
    ziehen_mit(&mut a, p0, p1, STRG, PointerButton::Primary);
    assert_eq!(marquee(&a), Some((1.0, 3.0, 1)));
    assert_eq!(lagen(&a, 0), vec![(0.0, 8.0)], "Clip nicht verschoben");
}

#[test]
fn marquee_entf_loescht_inhalt_und_strg_z() {
    let mut a = drei_spuren();
    a.werkzeug("Marquee");
    bereich(&mut a, 2.0, 6.0);
    a.taste(Key::Delete, Modifiers::NONE);
    for s in 0..3 {
        assert_eq!(lagen(&a, s), vec![(0.0, 2.0), (6.0, 2.0)], "Spur {s}");
    }
    // af-52 (Stevens Antwort vom 1.12.): Entf hebt den Bereich mit auf
    assert_eq!(marquee(&a), None, "nach Entf steht kein Bereich mehr");
    // Noten im rechten Stück: 6 und 7 (relativ 0 und 1)
    let r = a.app().projekt().spuren[0].clips.iter().find(|c| c.position == 6.0).unwrap();
    let ClipInhalt::Midi(m) = &r.inhalt else { panic!() };
    assert_eq!(m.noten.iter().map(|n| n.start).collect::<Vec<_>>(), vec![0.0, 1.0]);
    a.taste(Key::Z, STRG);
    for s in 0..3 {
        assert_eq!(lagen(&a, s), vec![(0.0, 8.0)], "Strg+Z, Spur {s}");
    }
    // noch ein Entf ohne Bereich und ohne Auswahl löscht nichts (auch keine Spur)
    a.taste(Key::Delete, Modifiers::NONE);
    assert_eq!(a.app().projekt().spuren.len(), 3);
    for s in 0..3 {
        assert_eq!(lagen(&a, s), vec![(0.0, 8.0)], "zweites Entf, Spur {s}");
    }
}

/// af-52: Die Rücktaste ist dieselbe Aktion wie Entf, auch sie hebt den Bereich auf.
#[test]
fn marquee_ruecktaste_loescht_und_hebt_auf() {
    let mut a = drei_spuren();
    a.werkzeug("Marquee");
    let (p0, p1) = (a.in_spur(0, 2.0), a.in_spur(1, 6.0));
    ziehen_mit(&mut a, p0, p1, Modifiers::NONE, PointerButton::Primary);
    assert_eq!(marquee(&a), Some((2.0, 6.0, 2)));
    a.taste(Key::Backspace, Modifiers::NONE);
    assert_eq!(lagen(&a, 0), vec![(0.0, 2.0), (6.0, 2.0)]);
    assert_eq!(lagen(&a, 1), vec![(0.0, 2.0), (6.0, 2.0)]);
    assert_eq!(lagen(&a, 2), vec![(0.0, 8.0)], "die dritte Spur lag nicht im Bereich");
    assert_eq!(marquee(&a), None, "nach der Rücktaste steht kein Bereich mehr");
}

#[test]
fn marquee_kopieren_einfuegen_ausschneiden_teilen() {
    let mut a = drei_spuren();
    // Lücke: Spur 1 hat bei 2..4 nichts
    {
        let p = &mut a.h.state_mut().sitzung_mut().projekt;
        p.spuren[1].clips[0].laenge = 2.0;
        let vorlage = p.spuren[1].clips[0].clone();
        p.spuren[1].clips.push(Clip { id: osynth_modell::neue_id("clip"), position: 4.0, laenge: 4.0, ..vorlage });
    }
    a.schritte(2);
    a.werkzeug("Marquee");
    bereich(&mut a, 2.0, 6.0);
    a.ereignis(Event::Copy);
    // Startmarker auf 16 (Klick mit dem Marquee hebt den Bereich auf), dann einfügen
    let p = a.in_spur(0, 16.0);
    a.klick(p);
    a.ereignis(Event::Paste("OSYNTH: Bereich".into()));
    assert!(lagen(&a, 0).contains(&(16.0, 4.0)), "{:?}", lagen(&a, 0));
    // Spur 1: das Stück ab 4 landet bei 18, die Lücke vorne bleibt
    assert!(lagen(&a, 1).contains(&(18.0, 2.0)), "{:?}", lagen(&a, 1));
    assert!(!lagen(&a, 1).iter().any(|l| l.0 == 16.0));
    // Original unverändert
    assert!(lagen(&a, 0).contains(&(0.0, 8.0)));
    // Strg+T teilt an den Bereichsgrenzen
    bereich(&mut a, 1.0, 3.0);
    a.taste(Key::T, STRG);
    assert!(lagen(&a, 0).starts_with(&[(0.0, 1.0), (1.0, 2.0), (3.0, 5.0)]), "{:?}", lagen(&a, 0));
    assert_eq!(a.app().auswahl().clips.len(), 3, "Stücke im Bereich gewählt (eins je Spur)");
    // Strg+X schneidet aus
    a.taste(Key::Z, STRG);
    bereich(&mut a, 1.0, 3.0);
    a.ereignis(Event::Cut);
    assert!(lagen(&a, 0).starts_with(&[(0.0, 1.0), (3.0, 5.0)]), "{:?}", lagen(&a, 0));
    // af-52 deckt nur Entf: Nach Strg+X bleibt der Bereich stehen (Einfügen an derselben Stelle
    // oder ein neuer Schnitt gehen ohne neues Ziehen)
    assert_eq!(marquee(&a), Some((1.0, 3.0, 3)), "Strg+X lässt den Bereich stehen");
}

/// Sechs Clips: je Spur 0..8 und 16..24, Spur 1 hat bei 2..4 eine Lücke.
fn mit_ziel() -> Probe {
    let mut a = drei_spuren();
    {
        let p = &mut a.h.state_mut().sitzung_mut().projekt;
        p.spuren[1].clips[0].laenge = 2.0;
        let vorlage = p.spuren[1].clips[0].clone();
        p.spuren[1].clips.push(Clip { id: osynth_modell::neue_id("clip"), position: 4.0, laenge: 4.0, ..vorlage });
        for s in &mut p.spuren {
            let noten = (0..8).map(|i| note(i as f64)).collect();
            s.clip_hinzufuegen("Ziel", 16.0, 8.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() }));
        }
    }
    a.schritte(2);
    a
}

/// af-51 (Stevens Antwort vom 1.12.): Strg+V nach einer Marquee-Kopie leert erst den Zielbereich
/// (dieselben Spuren, dieselbe Zeitspanne, Clips an den Grenzen geteilt), dann wird eingefügt.
/// Ein Rückgängig-Schritt.
#[test]
fn marquee_einfuegen_leert_das_ziel() {
    let mut a = mit_ziel();
    a.werkzeug("Marquee");
    bereich(&mut a, 2.0, 6.0);
    a.ereignis(Event::Copy);
    // Startmarker auf 18, mitten in den Clips am Ziel (der Klick wählt Spur 0)
    let p = a.in_spur(0, 18.0);
    a.klick(p);
    let vorher: Vec<_> = (0..3).map(|s| lagen(&a, s)).collect();
    assert_eq!(vorher[0], vec![(0.0, 8.0), (16.0, 8.0)]);
    a.ereignis(Event::Paste("OSYNTH: Bereich".into()));
    // Spur 0 und 2: Der Clip am Ziel ist bei 18 und 22 geteilt, dazwischen liegt nur die Kopie
    for s in [0, 2] {
        assert_eq!(lagen(&a, s), vec![(0.0, 8.0), (16.0, 2.0), (18.0, 4.0), (22.0, 2.0)], "Spur {s}");
    }
    // Spur 1: Die Lücke der Kopie (2..4) ist am Ziel auch leer (18..20), nichts liegt übereinander
    assert_eq!(lagen(&a, 1), vec![(0.0, 2.0), (4.0, 4.0), (16.0, 2.0), (20.0, 2.0), (22.0, 2.0)]);
    // die Reste des Zielclips spielen an ihrer Stelle weiter: rechts die Noten 6 und 7
    let rechts = a.app().projekt().spuren[0].clips.iter().find(|c| c.position == 22.0).unwrap();
    let ClipInhalt::Midi(m) = &rechts.inhalt else { panic!() };
    assert_eq!(m.noten.iter().map(|n| n.start).collect::<Vec<_>>(), vec![0.0, 1.0]);
    assert_eq!(rechts.name, "Ziel");
    // die Kopie ist gewählt, das Original unverändert
    let gewaehlt: Vec<(f64, f64)> = a.app().auswahl().clips.iter().map(|id| (clip(&a, id).position, clip(&a, id).laenge)).collect();
    assert_eq!(gewaehlt.len(), 3, "{gewaehlt:?}");
    assert!(gewaehlt.contains(&(18.0, 4.0)) && gewaehlt.contains(&(20.0, 2.0)), "{gewaehlt:?}");
    // ein einziger Rückgängig-Schritt holt alles zurück, Wiederholen stellt es wieder her
    a.taste(Key::Z, STRG);
    for (s, v) in vorher.iter().enumerate() {
        assert_eq!(&lagen(&a, s), v, "Strg+Z, Spur {s}");
    }
    a.taste(Key::Z, Modifiers { shift: true, ..STRG });
    assert_eq!(lagen(&a, 0), vec![(0.0, 8.0), (16.0, 2.0), (18.0, 4.0), (22.0, 2.0)], "Strg+Umschalt+Z");
}

/// af-51: Der Zielbereich liegt auf den Spuren, auf denen die Kopie landet: Eine Kopie von Spur 0
/// landet auf der gewählten Spur 2, nur dort wird geleert.
#[test]
fn marquee_einfuegen_leert_nur_die_zielspuren() {
    let mut a = mit_ziel();
    a.werkzeug("Marquee");
    let (p0, p1) = (a.in_spur(0, 2.0), a.in_spur(0, 6.0));
    ziehen_mit(&mut a, p0, p1, Modifiers::NONE, PointerButton::Primary);
    assert_eq!(marquee(&a), Some((2.0, 6.0, 1)));
    a.ereignis(Event::Copy);
    let p = a.in_spur(2, 18.0);
    a.klick(p);
    a.ereignis(Event::Paste("OSYNTH: Bereich".into()));
    assert_eq!(lagen(&a, 2), vec![(0.0, 8.0), (16.0, 2.0), (18.0, 4.0), (22.0, 2.0)]);
    assert_eq!(lagen(&a, 0), vec![(0.0, 8.0), (16.0, 8.0)], "Spur 0 bleibt, wie sie war");
    assert_eq!(lagen(&a, 1), vec![(0.0, 2.0), (4.0, 4.0), (16.0, 8.0)], "Spur 1 bleibt, wie sie war");
}

/// af-51 gilt nur für die Marquee-Kopie: Normal kopierte Clips liegen nach dem Einfügen weiter
/// über dem, was am Ziel liegt.
#[test]
fn clips_einfuegen_leert_das_ziel_nicht() {
    let mut a = mit_ziel();
    let p = a.in_spur(0, 3.0);
    a.klick(p);
    assert_eq!(a.app().auswahl().clips.len(), 1);
    a.ereignis(Event::Copy);
    // Startmarker auf 18 über das Marquee-Werkzeug (Klick), dann einfügen
    a.werkzeug("Marquee");
    let p = a.in_spur(0, 18.0);
    a.klick(p);
    a.ereignis(Event::Paste("OSYNTH: 1 Clip".into()));
    assert_eq!(lagen(&a, 0), vec![(0.0, 8.0), (16.0, 8.0), (18.0, 8.0)], "der Zielclip bleibt ganz");
    // auch nach einer früheren Marquee-Kopie: Die neuere Clip-Kopie zählt
    bereich(&mut a, 2.0, 6.0);
    a.ereignis(Event::Copy);
    a.taste(Key::Escape, Modifiers::NONE);
    a.werkzeug("Zeiger");
    let p = a.in_spur(1, 5.0);
    a.klick(p);
    a.ereignis(Event::Copy);
    a.werkzeug("Marquee");
    let p = a.in_spur(1, 18.0);
    a.klick(p);
    a.ereignis(Event::Paste("OSYNTH: 1 Clip".into()));
    assert_eq!(lagen(&a, 1), vec![(0.0, 2.0), (4.0, 4.0), (16.0, 8.0), (18.0, 4.0)], "Clip-Kopie leert nichts");
}

#[test]
fn marquee_zeiger_klick_teilt_und_waehlt() {
    let mut a = drei_spuren();
    a.werkzeug("Marquee");
    bereich(&mut a, 2.0, 4.0);
    a.werkzeug("Zeiger");
    assert!(marquee(&a).is_some(), "Werkzeugwechsel lässt den Bereich stehen");
    let p = a.in_spur(1, 3.0);
    a.klick(p);
    assert_eq!(marquee(&a), None);
    for s in 0..3 {
        assert_eq!(lagen(&a, s), vec![(0.0, 2.0), (2.0, 2.0), (4.0, 4.0)]);
    }
    let gewaehlt: Vec<(f64, f64)> = a.app().auswahl().clips.iter().map(|id| (clip(&a, id).position, clip(&a, id).laenge)).collect();
    assert_eq!(gewaehlt, vec![(2.0, 2.0); 3]);
}

#[test]
fn marquee_cycle_und_wiedergabe_bis_zum_ende() {
    let mut a = drei_spuren();
    a.werkzeug("Marquee");
    bereich(&mut a, 2.0, 3.0);
    a.taste(Key::C, Modifiers::NONE);
    let l = a.app().projekt().loop_bereich;
    assert!(l.an && l.start == 2.0 && l.ende == 3.0, "Cycle auf den Bereich: {l:?}");
    a.h.state_mut().sitzung_mut().projekt.loop_bereich.an = false;
    // Leertaste spielt den Bereich (1 Schlag = 0,5 s) und stoppt am Ende
    a.taste(Key::Space, Modifiers::NONE);
    a.warten(0.2);
    assert!(a.app().status().spielt, "spielt");
    assert!(a.app().status().position >= 2.0);
    a.warten(1.0);
    assert!(!a.app().status().spielt, "stoppt am Ende des Bereichs");
    assert!((a.app().status().position - 2.0).abs() < 0.05, "zurück an den Anfang: {}", a.app().status().position);
}

#[test]
fn marquee_mit_audio_loop_und_blenden() {
    let mut a = app();
    a.spur("Audiospur");
    {
        let p = &mut a.h.state_mut().sitzung_mut().projekt;
        let s = osynth_modell::SampleVerweis { datei: "x.wav".into(), inhalt: osynth_modell::Inhalt::von_bytes(b"x"), bytes: 1 };
        let mut x = AudioClip::neu(s);
        x.einblenden = 0.5;
        x.ausblenden = 0.5;
        p.spuren[0].clip_hinzufuegen("Loop", 0.0, 8.0, ClipInhalt::Audio(x)).schleife = Some(osynth_modell::Schleife { laenge: 2.0, versatz: 0.0 });
    }
    a.schritte(2);
    a.werkzeug("Marquee");
    let (p0, p1) = (a.in_spur(0, 3.0), a.in_spur(0, 5.0));
    ziehen_mit(&mut a, p0, p1, Modifiers::NONE, PointerButton::Primary);
    a.taste(Key::Delete, Modifiers::NONE);
    assert_eq!(lagen(&a, 0), vec![(0.0, 3.0), (5.0, 3.0)]);
    let r = a.app().projekt().spuren[0].clips.iter().find(|c| c.position == 5.0).unwrap();
    assert_eq!(r.loop_werte().map(|s| s.versatz), Some(1.0), "Loop läuft im Song weiter");
    let ClipInhalt::Audio(x) = &r.inhalt else { panic!() };
    assert_eq!((x.einblenden, x.ausblenden), (0.0, 0.5), "Blende außen bleibt, am Schnitt keine");
}

// ---------------------------------------------------------------------------------------
// Kleben, Stumm, Zoom, Solo
// ---------------------------------------------------------------------------------------

#[test]
fn kleben_midi() {
    let mut a = drei_spuren();
    a.werkzeug("Schere");
    let p = a.in_spur(0, 4.0);
    a.klick(p);
    assert_eq!(lagen(&a, 0), vec![(0.0, 4.0), (4.0, 4.0)]);
    a.werkzeug("Kleben");
    let (x, y) = (a.in_spur(0, 2.0), a.in_spur(0, 6.0));
    a.klick(x);
    klick_mit(&mut a, y, Modifiers::SHIFT, PointerButton::Primary);
    assert_eq!(a.app().auswahl().clips.len(), 2);
    a.klick(y);
    assert_eq!(lagen(&a, 0), vec![(0.0, 8.0)]);
    let ClipInhalt::Midi(m) = &a.app().projekt().spuren[0].clips[0].inhalt else { panic!() };
    assert_eq!(m.noten.len(), 8, "alle Noten im geklebten Clip");
    a.taste(Key::Z, STRG);
    assert_eq!(lagen(&a, 0), vec![(0.0, 4.0), (4.0, 4.0)], "Strg+Z");
}

/// af-53 (Stevens Antwort vom 1.12.): Stumme Clips der Gruppe klingen im geklebten Clip wieder
/// mit, der geklebte Clip ist nicht stumm. Auch wenn alle Clips der Gruppe stumm sind.
#[test]
fn kleben_midi_nimmt_stumme_clips_mit() {
    for alle_stumm in [false, true] {
        let mut a = drei_spuren();
        a.werkzeug("Schere");
        let p = a.in_spur(0, 4.0);
        a.klick(p);
        assert_eq!(lagen(&a, 0), vec![(0.0, 4.0), (4.0, 4.0)]);
        let (x, y) = (a.in_spur(0, 2.0), a.in_spur(0, 6.0));
        // das rechte Stück (und im zweiten Durchgang auch das linke) mit dem Stumm-Werkzeug stumm
        a.werkzeug("Stumm");
        a.klick(y);
        if alle_stumm {
            a.klick(x);
        }
        let stumm: Vec<bool> = a.app().projekt().spuren[0].clips.iter().map(|c| c.stumm).collect();
        assert_eq!(stumm.iter().filter(|s| **s).count(), if alle_stumm { 2 } else { 1 });
        a.werkzeug("Kleben");
        a.klick(x);
        klick_mit(&mut a, y, Modifiers::SHIFT, PointerButton::Primary);
        assert_eq!(a.app().auswahl().clips.len(), 2);
        a.klick(y);
        assert_eq!(lagen(&a, 0), vec![(0.0, 8.0)]);
        let c = &a.app().projekt().spuren[0].clips[0];
        assert!(!c.stumm, "der geklebte Clip ist nicht stumm (alle stumm: {alle_stumm})");
        let ClipInhalt::Midi(m) = &c.inhalt else { panic!() };
        let starts: Vec<f64> = m.noten.iter().map(|n| n.start).collect();
        assert_eq!(starts, (0..8).map(|i| i as f64).collect::<Vec<_>>(), "die Noten der stummen Clips sind dabei (alle stumm: {alle_stumm})");
        a.taste(Key::Z, STRG);
        assert_eq!(lagen(&a, 0), vec![(0.0, 4.0), (4.0, 4.0)], "Strg+Z");
        assert_eq!(a.app().projekt().spuren[0].clips.iter().filter(|c| c.stumm).count(), if alle_stumm { 2 } else { 1 }, "Strg+Z bringt die stummen Clips stumm zurück");
    }
}

#[test]
fn stumm_klick_und_ziehen() {
    let mut a = drei_spuren();
    a.werkzeug("Stumm");
    let p = a.in_spur(0, 3.0);
    a.klick(p);
    let id0 = clip_id(&a, 0, 0);
    assert!(clip(&a, &id0).stumm);
    a.klick(p);
    assert!(!clip(&a, &id0).stumm, "noch ein Klick schaltet zurück");
    // Ziehen über drei Clips schaltet alle gleich
    let (p0, p1) = (a.in_spur(0, 3.0), a.in_spur(2, 3.0));
    ziehen_mit(&mut a, p0, p1, Modifiers::NONE, PointerButton::Primary);
    for s in 0..3 {
        assert!(a.app().projekt().spuren[s].clips[0].stumm, "Spur {s}");
    }
}

#[test]
fn zoom_rechteck_und_zurueck() {
    let mut a = drei_spuren();
    a.werkzeug("Zoom");
    let vorher = (a.app().arrangement().achse.px_pro_schlag, a.app().arrangement().v_zoom);
    let (p0, p1) = (a.in_spur(0, 2.0), a.in_spur(1, 4.0));
    ziehen_mit(&mut a, p0, p1, Modifiers::NONE, PointerButton::Primary);
    let nach = (a.app().arrangement().achse.px_pro_schlag, a.app().arrangement().v_zoom);
    assert!(nach.0 > vorher.0 * 3.0, "waagrecht hinein: {vorher:?} → {nach:?}");
    assert!(nach.1 > vorher.1, "senkrecht hinein: {vorher:?} → {nach:?}");
    let x2 = a.app().arrangement().x_von(2.0);
    let sp = a.app().arrangement().spur_lage(0).unwrap();
    assert!(x2 > sp.min.x && x2 < sp.min.x + 100.0, "Schlag 2 links im Bild");
    let p = a.in_spur(0, 3.0);
    a.klick(p);
    let zurueck = (a.app().arrangement().achse.px_pro_schlag, a.app().arrangement().v_zoom);
    assert_eq!(zurueck, vorher, "Klick zoomt zurück");
}

#[test]
fn solo_halten_spielt_und_loslassen_stoppt() {
    let mut a = drei_spuren();
    let marker = a.app().startmarker();
    a.werkzeug("Solo");
    let p = a.in_spur(1, 4.0);
    druck(&mut a, p, true, Modifiers::NONE, PointerButton::Primary);
    a.warten(0.3);
    assert!(a.app().clip_solo_laeuft());
    assert!(a.app().status().spielt, "spielt, solange gedrückt");
    assert!(a.app().status().position >= 4.0, "ab der Klickstelle: {}", a.app().status().position);
    druck(&mut a, p, false, Modifiers::NONE, PointerButton::Primary);
    a.warten(0.2);
    assert!(!a.app().clip_solo_laeuft());
    assert!(!a.app().status().spielt, "Loslassen stoppt");
    assert_eq!(a.app().startmarker(), marker, "Startmarker unberührt");
    assert!(!a.app().projekt().spuren.iter().any(|s| s.kanal.solo), "Projekt unverändert");
}

// ---------------------------------------------------------------------------------------
// Blende und Einrasten
// ---------------------------------------------------------------------------------------

/// Zwei Audioclips 0..8 und 8..16 aus einem echten Sample von 16 s (bei 120 BPM 32 Schläge),
/// wie nach einem Schnitt bei Schlag 8: Beide haben Ton jenseits der Grenze, den braucht eine
/// Überblendung (af-58).
fn zwei_audioclips(a: &mut Probe) -> (String, String) {
    a.spur("Audiospur");
    let tmp = tempfile::tempdir().unwrap();
    let wav = tmp.path().join("ton.wav");
    let spec = hound::WavSpec { channels: 1, sample_rate: 48_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(&wav, spec).unwrap();
    for i in 0..16 * 48_000 {
        w.write_sample(((i as f64 * 0.03).sin() * 8000.0) as i16).unwrap();
    }
    w.finalize().unwrap();
    let s = a.h.state_mut().sitzung_mut().sample_importieren(&wav).unwrap().sample;
    let p = &mut a.h.state_mut().sitzung_mut().projekt;
    p.tempo = 120.0;
    let x = p.spuren[0].clip_hinzufuegen("A", 0.0, 8.0, ClipInhalt::Audio(AudioClip::neu(s.clone()))).id.clone();
    let mut rechts = AudioClip::neu(s);
    rechts.versatz_s = 4.0;
    let y = p.spuren[0].clip_hinzufuegen("B", 8.0, 8.0, ClipInhalt::Audio(rechts)).id.clone();
    // die Länge des Samples kommt aus der Wellenform-Übersicht (im Hintergrund berechnet)
    a.warten(0.6);
    (x, y)
}

fn audio(a: &Probe, id: &str) -> AudioClip {
    match &clip(a, id).inhalt {
        ClipInhalt::Audio(x) => x.clone(),
        _ => panic!(),
    }
}

#[test]
fn blende_ueberblendung_und_alt_klick() {
    let mut a = app();
    let (x, y) = zwei_audioclips(&mut a);
    a.werkzeug("Blende");
    // am Anfang von A nach rechts: Einblende
    let (p0, p1) = (a.in_spur(0, 0.1), a.in_spur(0, 2.0));
    ziehen_mit(&mut a, p0, p1, Modifiers::NONE, PointerButton::Primary);
    assert!((audio(&a, &x).einblenden - 2.0).abs() < 0.02, "Einblende vom Anfang bis zur Maus: {}", audio(&a, &x).einblenden);
    // über die Grenze, schief von 7,5 bis 9,5: Überblendung mittig (af-58), links 1, rechts 1
    let (p0, p1) = (a.in_spur(0, 7.5), a.in_spur(0, 9.5));
    ziehen_mit(&mut a, p0, p1, Modifiers::NONE, PointerButton::Primary);
    let (ax, ay) = (audio(&a, &x), audio(&a, &y));
    assert!((ax.ausblenden - 1.0).abs() < 0.02 && (ax.ueber_ende - 1.0).abs() < 0.02, "{ax:?}");
    assert!((ay.einblenden - 1.0).abs() < 0.02 && (ay.ueber_anfang - 1.0).abs() < 0.02, "{ay:?}");
    // Alt+Klick auf den Anfang von B entfernt die Überblendung (beide Seiten)
    let p = a.in_spur(0, 9.0);
    klick_mit(&mut a, p, Modifiers::ALT, PointerButton::Primary);
    let (ax, ay) = (audio(&a, &x), audio(&a, &y));
    assert_eq!((ax.ausblenden, ax.ueber_ende, ay.einblenden, ay.ueber_anfang), (0.0, 0.0, 0.0, 0.0));
    assert!(ax.einblenden > 1.0, "die Einblende von A bleibt");
    a.taste(Key::Z, STRG);
    assert!(audio(&a, &y).ueber_anfang > 0.9, "Strg+Z holt die Überblendung zurück");
}

#[test]
fn einrasten_aufheben_mit_alt_umschalt() {
    let mut a = drei_spuren();
    let id = clip_id(&a, 0, 0);
    // rechten Rand ziehen: mit Raster auf 1/16, mit Alt+Umschalt frei
    let rand = |a: &Probe| {
        let r = a.app().arrangement().spur_lage(0).unwrap();
        Pos2::new(a.app().arrangement().x_von(8.0) - 3.0, r.max.y - 8.0)
    };
    let p0 = rand(&a);
    let p1 = Pos2::new(a.app().arrangement().x_von(9.13), p0.y);
    ziehen_mit(&mut a, p0, p1, Modifiers::NONE, PointerButton::Primary);
    let l = clip(&a, &id).laenge;
    assert!((l * 4.0 - (l * 4.0).round()).abs() < 1e-9, "eingerastet: {l}");
    let p0 = rand(&a);
    let p0 = Pos2::new(a.app().arrangement().x_von(clip(&a, &id).laenge) - 3.0, p0.y);
    let p1 = Pos2::new(a.app().arrangement().x_von(10.13), p0.y);
    ziehen_mit(&mut a, p0, p1, ALT_UMSCHALT, PointerButton::Primary);
    let l = clip(&a, &id).laenge;
    assert!((l * 4.0 - (l * 4.0).round()).abs() > 0.05, "frei mit Alt+Umschalt: {l}");
    // Verschieben mit Alt+Umschalt: frei (und Alt kopiert weiter)
    a.taste(Key::Escape, Modifiers::NONE);
    let n = a.clips();
    let p0 = a.in_spur(1, 3.0);
    let p1 = Pos2::new(a.app().arrangement().x_von(12.07), p0.y);
    ziehen_mit(&mut a, p0, p1, ALT_UMSCHALT, PointerButton::Primary);
    assert_eq!(a.clips(), n + 1, "Alt kopiert weiter");
    let neu = a.app().projekt().spuren[1].clips.iter().map(|c| c.position).fold(0.0, f64::max);
    assert!((neu * 4.0 - (neu * 4.0).round()).abs() > 0.05, "frei verschoben: {neu}");
    let _ = SpurArt::Audio;
}
