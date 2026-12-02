//! Drummer (OSY-27) durch die echte App mit simulierter Maus und Tastatur: Stil aus der Leiste
//! auf eine Spur und unter die Spuren ziehen, Punkt im Feld ziehen (die Steps ändern sich),
//! Schalter einer Gruppe, Regler, Drehregler, „Neu würfeln“, gesperrte Steps, „Von Hand weiter“,
//! Rückgängig für alles, Stilwechsel über die Leiste, Takte blättern, Wiedergabe.
//! Dazu die Werks-Kits ohne Drummer: neue Spur mit Kit, Kit wechseln, Werks-Klang als Zeile.
//! Engine ohne Audio-Gerät (nie hörbar).
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::drummer::DrummerLage;
use osynth::leiste::Liste;
use osynth::steps::Masse;
use osynth::{bearbeiten as b, theme, werkskit};
use osynth_modell::drummer::{DrummerEinstellungen, KitArt, Stil};
use osynth_modell::{ClipInhalt, Muster, PluginFormat, SpurArt};

struct Pr {
    h: Harness<'static, App>,
    tmp: tempfile::TempDir,
}

fn aufbauen() -> Pr {
    let tmp = tempfile::tempdir().unwrap();
    let app = App::aufbauen(&egui::Context::default(), None, Start::Vorfuehrung { ordner: tmp.path().join("Projekt"), mitschnitt: tmp.path().join("ton.wav") });
    let h = Harness::builder()
        .with_size(vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    let mut pr = Pr { h, tmp };
    pr.schritte(4);
    pr
}

const STRG: Modifiers = Modifiers { alt: false, ctrl: true, shift: false, mac_cmd: false, command: true };

impl Pr {
    fn app(&self) -> &App {
        self.h.state()
    }

    fn schritte(&mut self, n: usize) {
        for _ in 0..n {
            self.h.step();
        }
    }

    fn maus(&mut self, p: Pos2, taste: PointerButton, an: bool) {
        self.h.event(Event::PointerMoved(p));
        self.h.event(Event::PointerButton { pos: p, button: taste, pressed: an, modifiers: Modifiers::NONE });
        self.h.step();
    }

    fn klick(&mut self, p: Pos2) {
        self.h.event(Event::PointerMoved(p));
        self.h.step();
        self.maus(p, PointerButton::Primary, true);
        self.maus(p, PointerButton::Primary, false);
        // länger als die Doppelklick-Frist, damit der nächste Klick kein Doppelklick wird
        self.schritte(24);
    }

    fn rechtsklick(&mut self, p: Pos2) {
        self.h.event(Event::PointerMoved(p));
        self.h.step();
        self.maus(p, PointerButton::Secondary, true);
        self.maus(p, PointerButton::Secondary, false);
        self.schritte(12);
    }

    fn doppelklick(&mut self, p: Pos2) {
        self.h.event(Event::PointerMoved(p));
        self.schritte(24);
        for _ in 0..2 {
            self.maus(p, PointerButton::Primary, true);
            self.maus(p, PointerButton::Primary, false);
        }
        self.schritte(6);
    }

    /// Ziehen mit gedrückter Maustaste; `mitte` läuft nach jedem Schritt (z. B. zum Messen).
    fn ziehen(&mut self, von: Pos2, nach: Pos2) {
        self.h.event(Event::PointerMoved(von));
        self.h.step();
        self.maus(von, PointerButton::Primary, true);
        for i in 1..=10 {
            self.h.event(Event::PointerMoved(von + (nach - von) * (i as f32 / 10.0)));
            self.h.step();
        }
        self.maus(nach, PointerButton::Primary, false);
        self.schritte(24);
    }

    fn wo(&mut self, name: &str) -> Pos2 {
        self.h.step();
        self.h.query_all_by_label(name).last().map(|n| n.rect().center()).unwrap_or_else(|| panic!("„{name}“ fehlt"))
    }

    fn klick_auf(&mut self, name: &str) {
        let p = self.wo(name);
        self.klick(p);
    }

    /// „Drummer“ in der Leiste ganz links (den Namen trägt auch der Schalter im Editor).
    fn leiste_drummer(&mut self) {
        self.h.step();
        let p = self.h.query_all_by_label("Drummer").map(|n| n.rect().center()).min_by(|a, b| a.x.total_cmp(&b.x)).expect("„Drummer“ in der Leiste");
        assert!(p.x < theme::LEISTE_B + 10.0, "{p:?}");
        self.klick(p);
    }

    fn taste(&mut self, key: Key, mods: Modifiers) {
        for an in [true, false] {
            self.h.event(Event::Key { key, physical_key: None, pressed: an, repeat: false, modifiers: mods });
            self.h.step();
        }
        self.schritte(3);
    }

    fn rueckgaengig(&mut self) {
        self.taste(Key::Z, STRG);
    }

    fn wiederholen(&mut self) {
        self.taste(Key::Z, Modifiers { shift: true, ..STRG });
    }

    fn in_spur(&self, i: usize, s: f64) -> Pos2 {
        let a = self.app().arrangement();
        pos2(a.x_von(s), a.spur_lage(i).expect("Spur sichtbar").center().y)
    }

    /// Fläche unter den Spuren bei Schlag `s`.
    fn unter_den_spuren(&self, s: f64) -> Pos2 {
        let a = self.app().arrangement();
        let unten = (0..self.app().projekt().spuren.len()).filter_map(|i| a.spur_lage(i)).map(|r| r.max.y).fold(a.lineal_y() + theme::LINEAL_H / 2.0, f32::max);
        pos2(a.x_von(s) + 2.0, unten + 30.0)
    }

    fn stil(&self, stil: Stil) -> Pos2 {
        self.app().leiste().drummer.zeile_lage(stil).expect("Stil in der Liste").center()
    }

    fn lage(&self) -> DrummerLage {
        self.app().drummer().lage()
    }

    /// Muster des Clips im Editor.
    fn muster(&self) -> Muster {
        let p = self.app().projekt();
        let id = self.app().pianoroll().clip.clone().expect("Clip im Editor");
        p.muster_von(b::clip(p, &id).expect("Clip")).expect("Muster-Clip").clone()
    }

    fn e(&self) -> DrummerEinstellungen {
        self.muster().drummer_an().expect("Drummer ist an").clone()
    }

    fn steps(&self, ton: u8) -> Vec<u16> {
        let m = self.muster();
        m.zeile_fuer_ton(ton).map(|z| z.steps.iter().filter(|s| s.nr < m.steps()).map(|s| s.nr).collect()).unwrap_or_default()
    }

    fn schlaege(&self) -> usize {
        let m = self.muster();
        m.zeilen.iter().map(|z| z.steps.iter().filter(|s| s.nr < m.steps()).count()).sum()
    }
}

/// Der ganze Weg von Hand.
#[test]
fn stil_ziehen_feld_schalter_wuerfeln_von_hand() {
    let mut pr = aufbauen();
    // 1. Leiste „Drummer“ ist scharf
    pr.leiste_drummer();
    assert_eq!(pr.app().leiste().offen, Some(Liste::Drummer));
    for stil in Stil::ALLE {
        pr.wo(stil.name());
    }

    // 2. „Techno“ unter die Spuren ziehen: neue Spur mit dem Kit des Stils und ein Drummer-Clip
    let (von, ziel) = (pr.stil(Stil::Techno), pr.unter_den_spuren(8.0));
    pr.ziehen(von, ziel);
    let clip1 = {
        let p = pr.app().projekt();
        assert_eq!(p.spuren.len(), 1, "neue Spur");
        let s = &p.spuren[0];
        assert_eq!((s.name.as_str(), s.art), ("Drums", SpurArt::Midi));
        let kit = s.drumkit.as_ref().expect("Drum-Kit");
        assert_eq!(kit.werk, Some(KitArt::Hart), "Techno bringt das Kit „Hart“ mit");
        assert_eq!(kit.klaenge.len(), 12);
        assert_eq!(werkskit::instrument_text(s).as_deref(), Some("Drum-Kit · Hart"));
        // die Klänge liegen als Samples im Projekt
        assert_eq!(p.samples().count(), 12);
        for k in &kit.klaenge {
            let pfad = pr.app().sitzung().sample_pfad(&k.sample);
            assert!(pfad.is_file() && pfad.starts_with(pr.tmp.path().join("Projekt")), "{}", pfad.display());
        }
        assert_eq!(s.clips.len(), 1);
        let c = &s.clips[0];
        assert_eq!((c.position, c.laenge), (8.0, 32.0), "acht Takte ab der Stelle, eingerastet");
        assert!(p.drummer_clip(c), "Muster-Clip mit eingeschaltetem Drummer");
        assert!(c.name.starts_with("Techno · "), "{}", c.name);
        assert_eq!(osynth::drummer::clip_mit_marke(p, c).unwrap().name, format!("◆ {}", c.name));
        c.id.clone()
    };
    // der Clip ist gewählt und im Editor offen: links der Drummer, rechts die Steps (kompakt, gesperrt)
    assert_eq!(pr.app().pianoroll().clip.as_deref(), Some(clip1.as_str()));
    assert!(pr.lage().feld.is_positive(), "das Feld ist gezeichnet");
    let sl = pr.app().steps().lage();
    assert!(!sl.masse.bedienung && sl.masse.step_b <= Masse::KOMPAKT.step_b);
    assert!(sl.flaeche.min.x > pr.lage().feld.max.x, "die Steps stehen rechts vom Feld");
    assert_eq!(sl.zeilen, pr.muster().zeilen.iter().filter(|z| !z.steps.is_empty()).count(), "nur Zeilen mit Schlägen");
    let e0 = pr.e();
    assert_eq!((e0.stil, e0.laut, e0.komplex), (Stil::Techno, 0.5, 0.5));
    assert_eq!(pr.muster().steps(), 128);
    for z in 0..4 {
        assert!(pr.steps(36).contains(&(z * 4)), "Techno: Kick auf jeder Zählzeit");
    }

    // 3. „House“ auf die Spur ziehen, vor den ersten Clip: zweiter Drummer-Clip, das Kit bleibt
    let (von, ziel) = (pr.stil(Stil::House), pr.in_spur(0, 0.0) + vec2(1.0, 0.0));
    pr.ziehen(von, ziel);
    let clip2 = {
        let p = pr.app().projekt();
        assert_eq!((p.spuren.len(), p.spuren[0].clips.len()), (1, 2));
        let c = p.spuren[0].clips.iter().find(|c| c.id != clip1).unwrap();
        assert_eq!((c.position, c.laenge), (0.0, 8.0), "zwei Takte Platz bis zum nächsten Clip");
        assert!(c.name.starts_with("House · "), "{}", c.name);
        let kit = p.spuren[0].drumkit.as_ref().unwrap();
        assert_eq!((kit.werk, kit.klaenge.len(), p.samples().count()), (Some(KitArt::Hart), 12, 12), "die Spur hat schon ein Kit: es bleibt");
        c.id.clone()
    };
    assert_eq!(pr.app().pianoroll().clip.as_deref(), Some(clip2.as_str()), "der neue Clip ist im Editor");
    assert_eq!(pr.e().stil, Stil::House);
    assert_eq!(pr.muster().steps(), 32);
    // Strg+Z nimmt den Clip samt Muster zurück
    pr.rueckgaengig();
    assert_eq!((pr.app().projekt().spuren[0].clips.len(), pr.app().projekt().muster.len()), (1, 1));
    pr.wiederholen();
    assert_eq!((pr.app().projekt().spuren[0].clips.len(), pr.app().projekt().muster.len()), (2, 2));

    // 4. Doppelklick auf den Techno-Clip, dann den Punkt im Feld ziehen: die Steps ändern sich
    let p = pr.in_spur(0, 20.0);
    pr.doppelklick(p);
    assert_eq!(pr.app().pianoroll().clip.as_deref(), Some(clip1.as_str()));
    assert_eq!(pr.e(), e0);
    let vorher = pr.muster();
    let feld = pr.lage().feld;
    let nach = pos2(feld.min.x + feld.width() * 0.9, feld.min.y + feld.height() * 0.15);
    pr.ziehen(pr.lage().punkt, nach);
    let e1 = pr.e();
    assert!(e1.komplex > 0.85 && e1.laut > 0.8, "Punkt rechts oben: laut {} komplex {}", e1.laut, e1.komplex);
    assert!((pr.lage().punkt - nach).length() < 12.0, "der Punkt steht, wo die Maus losließ");
    let oben = pr.muster();
    assert_ne!(oben.zeilen, vorher.zeilen, "die Steps sind neu geschrieben");
    let n_oben = pr.schlaege();
    // nach links unten: einfacher und leiser, weniger Schläge, kleinerer Anschlag
    pr.ziehen(pr.lage().punkt, pos2(feld.min.x + feld.width() * 0.12, feld.min.y + feld.height() * 0.85));
    let e2 = pr.e();
    assert!(e2.komplex < 0.15 && e2.laut < 0.2);
    assert!(pr.schlaege() < n_oben, "einfacher: {} statt {n_oben} Schläge", pr.schlaege());
    let anschlag = |m: &Muster| m.zeile_fuer_ton(36).unwrap().anschlag(0).unwrap();
    assert!(anschlag(&pr.muster()) < anschlag(&oben), "leiser: der Anschlag der Kick sinkt");
    // eine Bewegung = ein Schritt
    pr.rueckgaengig();
    assert_eq!(pr.muster(), oben, "Strg+Z nimmt genau die letzte Bewegung zurück");
    pr.rueckgaengig();
    assert_eq!(pr.muster(), vorher);
    pr.wiederholen();
    assert_eq!(pr.muster(), oben);

    // 5. Schalter der Hats: die Hat-Zeilen sind leer, bleiben aber stehen, solange der Clip offen ist
    let zeilen = pr.app().steps().lage().zeilen;
    assert!(!pr.steps(42).is_empty());
    pr.klick(pr.lage().schalter[2].center());
    assert!(!pr.e().hats.an);
    assert!(pr.steps(42).is_empty() && pr.steps(46).is_empty() && pr.steps(51).is_empty(), "Hats aus");
    assert!(!pr.steps(36).is_empty(), "die Kick spielt weiter");
    assert_eq!(pr.app().steps().lage().zeilen, zeilen, "die Zeilen bleiben stehen");
    pr.rueckgaengig();
    assert_eq!(pr.muster(), oben);

    // 6. Regler der Kick ganz nach rechts, Drehregler „Ghosts“ hochziehen
    let r = pr.lage().regler[0];
    pr.ziehen(pos2(r.center().x, r.center().y), pos2(r.max.x + 30.0, r.center().y));
    assert_eq!(pr.e().kick.menge, 1.0);
    pr.rueckgaengig();
    assert_eq!(pr.muster(), oben);
    let k = pr.lage().knoepfe[2].center();
    pr.ziehen(k, k - vec2(0.0, 90.0));
    assert!(pr.e().ghosts > oben.drummer_an().unwrap().ghosts + 0.2, "Ghosts {}", pr.e().ghosts);
    pr.rueckgaengig();
    assert_eq!(pr.muster(), oben);

    // 7. „Neu würfeln“: neue Saat, andere Steps
    pr.klick_auf("Neu würfeln");
    assert_ne!(pr.e().saat, e1.saat);
    assert_ne!(pr.muster().zeilen, oben.zeilen);
    assert_eq!(pr.muster().name, osynth::drummer::muster_name(&pr.e()), "der Name nennt das Grundmuster");
    let gewuerfelt = pr.muster();
    pr.rueckgaengig();
    assert_eq!(pr.muster(), oben);
    pr.wiederholen();
    assert_eq!(pr.muster(), gewuerfelt);

    // 8. Takte blättern: acht Takte, zu sehen sind ganze Takte
    let (a, e, n) = pr.lage().takte;
    assert_eq!((a, n), (1, 8));
    assert!((1..8).contains(&e), "nicht alle Takte passen nebeneinander: {a}–{e}");
    pr.klick(pr.lage().blaettern[1].center());
    assert_eq!(pr.lage().takte, (e + 1, 2 * e, 8), "weitergeblättert");
    pr.klick(pr.lage().blaettern[0].center());
    assert_eq!(pr.lage().takte, (1, e, 8));

    // 9. Bei eingeschaltetem Drummer sind die Steps gesperrt
    let sl = pr.app().steps().lage();
    let frei = (0..16u16).find(|nr| pr.muster().zeilen.iter().find(|z| z.steps.iter().any(|s| s.nr < 128)).is_some_and(|z| z.anschlag(*nr).is_none())).unwrap();
    pr.klick(sl.step_rect(0, frei).center());
    pr.klick(sl.step_rect(0, 0).center());
    assert_eq!(pr.muster(), gewuerfelt, "ein Klick auf einen Step ändert nichts");

    // 10. „Von Hand weiter“: gewöhnlicher Step-Sequencer, die Steps bleiben und gehören jetzt mir
    pr.klick_auf("Von Hand weiter");
    {
        let m = pr.muster();
        assert!(m.drummer_an().is_none(), "Drummer aus");
        assert_eq!(m.noten(), gewuerfelt.noten(), "die geschriebenen Steps bleiben");
        let p = pr.app().projekt();
        assert!(!p.drummer_clip(b::clip(p, &clip1).unwrap()), "kein ◆ mehr");
    }
    let sl = pr.app().steps().lage();
    assert!(sl.masse.bedienung && sl.masse.step_b == Masse::NORMAL.step_b, "wieder der ganze Step-Sequencer");
    let ton = pr.muster().zeilen[0].ton;
    let hatte = pr.steps(ton).contains(&1);
    pr.klick(sl.step_rect(0, 1).center());
    assert_eq!(pr.steps(ton).contains(&1), !hatte, "jetzt setzt ein Klick den Step");
    let von_hand = pr.muster();

    // 11. Schalter „Drummer“: er schreibt wieder, mit denselben Einstellungen
    pr.klick(pr.lage().leiste[0].center());
    assert_eq!(pr.e(), *gewuerfelt.drummer_an().unwrap());
    assert_eq!(pr.muster().noten(), gewuerfelt.noten());
    // Rückgängig: mein Muster von Hand, dann der Step, dann wieder der Drummer
    pr.rueckgaengig();
    assert_eq!(pr.muster(), von_hand);
    pr.rueckgaengig();
    pr.rueckgaengig();
    assert_eq!(pr.muster(), gewuerfelt);

    // 12. Stil wechseln: Klick in der Leiste, solange der Clip offen ist
    pr.klick(pr.stil(Stil::UkGarage));
    let e = pr.e();
    assert_eq!((e.stil, e.swing, e.saat, e.komplex), (Stil::UkGarage, Stil::UkGarage.swing(), gewuerfelt.drummer_an().unwrap().saat, e1.komplex));
    assert!(pr.muster().name.starts_with("UK Garage · "));
    assert_eq!(b::clip(pr.app().projekt(), &clip1).unwrap().name, pr.muster().name, "der Clip heißt wie sein Muster");
    assert!((pr.muster().swing - 0.4).abs() < 1e-9);
    pr.rueckgaengig();
    assert_eq!(pr.muster(), gewuerfelt);

    // 13. Clip länger ziehen wäre Sache des Arrangements; hier: die Länge folgt dem Clip
    //     (der House-Clip kommt dabei weg, der Techno-Clip an den Anfang)
    pr.h.state_mut().einstellen(|p, _, _| {
        p.spuren[0].clips.retain(|c| c.id == clip1);
        let c = b::clip_mut(p, &clip1).unwrap();
        c.position = 0.0;
        c.laenge = 16.0;
    });
    pr.schritte(3);
    assert_eq!(pr.muster().steps(), 64);
    assert_eq!(pr.lage().takte.2, 4);

    //     und jetzt mit der Maus: rechte Kante (untere Hälfte) vier Takte länger ziehen
    let vier = pr.muster();
    let r = pr.app().arrangement().spur_lage(0).unwrap();
    let a = pr.app().arrangement();
    let (von, nach) = (pos2(a.x_von(16.0) - 3.0, r.max.y - 12.0), pos2(a.x_von(32.0), r.max.y - 12.0));
    pr.ziehen(von, nach);
    assert_eq!(b::clip(pr.app().projekt(), &clip1).unwrap().laenge, 32.0, "Clip auf acht Takte gezogen");
    let acht = pr.muster();
    assert_eq!((acht.steps(), pr.lage().takte.2), (128, 8), "das Muster ist mitgewachsen");
    for z in &vier.zeilen {
        let neu: Vec<_> = acht.zeile(&z.id).unwrap().steps.iter().filter(|s| s.nr < 64).copied().collect();
        let alt: Vec<_> = z.steps.iter().filter(|s| s.nr < 64).copied().collect();
        assert_eq!(neu, alt, "die ersten vier Takte bleiben ({})", z.name);
    }
    assert!(acht.zeilen.iter().any(|z| z.steps.iter().any(|s| (64..128).contains(&s.nr))), "die neuen Takte sind geschrieben");
    pr.rueckgaengig();
    assert_eq!(pr.muster(), vier, "Strg+Z: wieder vier Takte");

    // 14. Abspielen und dabei am Feld ziehen: das Kit klingt weiter, der laufende Step wandert
    let spur_id = pr.app().projekt().spuren[0].id.clone();
    pr.taste(Key::Space, Modifiers::NONE);
    let feld = pr.lage().feld;
    let mut spitzen = Vec::new();
    let mut laufend = std::collections::BTreeSet::new();
    let start = std::time::Instant::now();
    let mut gedrueckt = false;
    while start.elapsed().as_secs_f64() < 3.0 {
        let t = start.elapsed().as_secs_f32();
        if t > 1.0 && t < 2.0 {
            let p = pos2(feld.min.x + feld.width() * (0.2 + 0.6 * (t - 1.0)), feld.center().y);
            if !gedrueckt {
                pr.maus(p, PointerButton::Primary, true);
                gedrueckt = true;
            } else {
                pr.h.event(Event::PointerMoved(p));
            }
        } else if gedrueckt && t >= 2.0 {
            let p = pos2(feld.min.x + feld.width() * 0.8, feld.center().y);
            pr.maus(p, PointerButton::Primary, false);
            gedrueckt = false;
        }
        pr.h.step();
        let st = pr.app().status();
        if let Some((_, pg)) = st.pegel.iter().find(|(id, _)| id == &spur_id) {
            spitzen.push((t, pg.spitze[0]));
        }
        if let Some(nr) = osynth::steps::laufender_step(pr.app().projekt(), &pr.muster(), st) {
            laufend.insert(nr);
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    pr.taste(Key::Space, Modifiers::NONE);
    assert!(pr.e().komplex > 0.6, "das Feld ist beim Abspielen bewegt worden: {}", pr.e().komplex);
    for (von, bis) in [(0.3, 1.0), (1.0, 2.0), (2.0, 3.0)] {
        let spitze = spitzen.iter().filter(|(t, _)| *t >= von && *t < bis).map(|(_, s)| *s).fold(0f32, f32::max);
        assert!(spitze > 0.03, "zwischen {von} s und {bis} s klingt das Kit (Spitze {spitze})");
    }
    assert!(laufend.len() >= 8, "der laufende Step wandert: {laufend:?}");
}

/// Werks-Kits ohne Drummer: neue Spur mit Kit, Kit wechseln, einzelne Werks-Klänge als Zeile;
/// der Schalter „Drummer“ macht aus einem gewöhnlichen Muster einen Drummer-Clip.
#[test]
fn werkskits_und_schalter_drummer() {
    let mut pr = aufbauen();
    // 1. „+“ → „Drum-Kit Rund“
    pr.klick_auf("Spur hinzufügen");
    pr.klick_auf("Drum-Kit Rund");
    {
        let p = pr.app().projekt();
        assert_eq!(p.spuren.len(), 1);
        let kit = p.spuren[0].drumkit.as_ref().expect("Drum-Kit");
        assert_eq!((kit.werk, kit.klaenge.len()), (Some(KitArt::Rund), 12));
        assert!(kit.klaenge.iter().all(|k| k.sample.datei.starts_with("Rund ")));
        assert_eq!(werkskit::instrument_text(&p.spuren[0]).as_deref(), Some("Drum-Kit · Rund"));
        assert!(p.muster.is_empty(), "ein Kit ohne Drummer");
    }
    // Kick leiser und höher gestimmt, dann das Kit wechseln (Rechtsklick auf den Spurkopf)
    pr.h.state_mut().einstellen(|p, _, _| {
        let k = p.spuren[0].drumkit.as_mut().unwrap().klang_mut(36).unwrap();
        k.lautstaerke_db = -3.0;
        k.halbtoene = 2.0;
    });
    let ids: Vec<String> = pr.app().projekt().spuren[0].drumkit.as_ref().unwrap().klaenge.iter().map(|k| k.id.clone()).collect();
    let kopf = pr.app().arrangement().kopf_lage(0).expect("Spurkopf");
    pr.rechtsklick(pos2(kopf.min.x + 160.0, kopf.min.y + 14.0));
    pr.klick_auf("Drum-Kit Hart");
    {
        let kit = pr.app().projekt().spuren[0].drumkit.clone().unwrap();
        assert_eq!(kit.werk, Some(KitArt::Hart));
        assert!(kit.klaenge.iter().all(|k| k.sample.datei.starts_with("Hart ")), "alle zwölf Klänge ersetzt");
        assert_eq!(kit.klaenge.iter().map(|k| k.id.clone()).collect::<Vec<_>>(), ids, "die Klänge behalten ihre ID");
        let kick = kit.klang(36).unwrap();
        assert_eq!((kick.lautstaerke_db, kick.halbtoene), (-3.0, 0.0), "Lautstärke bleibt, die Tonhöhe gehörte zum alten Sample");
        for k in &kit.klaenge {
            assert!(pr.app().sitzung().sample_pfad(&k.sample).is_file());
        }
    }
    pr.rueckgaengig();
    assert_eq!(pr.app().projekt().spuren[0].drumkit.as_ref().unwrap().werk, Some(KitArt::Rund), "Strg+Z holt das alte Kit zurück");

    // 2. leeres Kit, Muster über das Rechtsklick-Menü der Spurfläche (st-m-02: der Stift
    //    zeichnet MIDI-Clips), Clip am rechten Rand auf vier Takte gezogen, „+ Zeile“ → Werks-Klang
    pr.klick_auf("Spur hinzufügen");
    pr.klick_auf("Spur mit Drum-Kit");
    assert_eq!(pr.app().projekt().spuren.len(), 2);
    pr.klick_auf("Linksklick-Werkzeug");
    pr.klick_auf("Zeiger");
    pr.rechtsklick(pr.in_spur(1, 0.05));
    pr.klick_auf(osynth::steps::MENUE_LEERES_MUSTER);
    let (a, e) = (pr.in_spur(1, 4.0) - vec2(3.0, 0.0), pr.in_spur(1, 15.9));
    pr.ziehen(a, e);
    {
        let c = &pr.app().projekt().spuren[1].clips[0];
        assert!(matches!(c.inhalt, ClipInhalt::Muster(_)));
        assert_eq!((c.position, c.laenge), (0.0, 16.0), "Muster-Clip über vier Takte");
    }
    pr.doppelklick(pr.in_spur(1, 3.0));
    assert!(pr.muster().zeilen.is_empty());
    pr.klick_auf("+ Zeile");
    pr.klick_auf("Druck");
    pr.klick_auf("Werks-Klang Clap");
    {
        let p = pr.app().projekt();
        let kit = p.spuren[1].drumkit.as_ref().unwrap();
        assert_eq!(kit.klaenge.len(), 1);
        assert_eq!((kit.klaenge[0].name.as_str(), kit.klaenge[0].ton, kit.klaenge[0].sample.datei.as_str()), ("Clap", 39, "Druck Clap.wav"));
        assert_eq!(kit.werk, None, "ein einzelner Klang macht noch kein Werks-Kit");
    }
    assert_eq!(pr.muster().zeilen.iter().map(|z| (z.name.clone(), z.ton)).collect::<Vec<_>>(), vec![("Clap".to_string(), 39)]);
    // derselbe Klang aus einem anderen Kit: eigener Name, nächster freier Ton
    pr.klick_auf("+ Zeile");
    pr.klick_auf("Hart");
    pr.klick_auf("Werks-Klang Clap");
    {
        let kit = pr.app().projekt().spuren[1].drumkit.clone().unwrap();
        assert_eq!(kit.klaenge.iter().map(|k| (k.name.clone(), k.ton)).collect::<Vec<_>>(), vec![("Clap".to_string(), 39), ("Clap Hart".to_string(), 40)]);
    }
    // Step von Hand setzen
    let sl = pr.app().steps().lage();
    pr.klick(sl.step_rect(0, 4).center());
    assert_eq!(pr.steps(39), vec![4]);
    let von_hand = pr.muster();

    // 3. Schalter „Drummer“ am gewöhnlichen Muster: Stil aus der Leiste (hier Trap), das Kit
    //    bekommt die fehlenden Klänge, die Länge folgt dem Clip
    pr.leiste_drummer();
    pr.klick(pr.stil(Stil::Trap));
    assert_eq!(pr.muster(), von_hand, "ein Klick auf einen Stil ändert ein gewöhnliches Muster nicht");
    pr.klick(pr.lage().leiste[0].center());
    {
        let e = pr.e();
        assert_eq!(e.stil, Stil::Trap);
        let m = pr.muster();
        assert_eq!((m.schritt, m.steps()), (osynth_modell::Schrittweite::Zweiunddreissigstel, 128), "vier Takte in 1/32");
        assert_eq!(m.swing, 0.0);
        assert_ne!(pr.steps(39), vec![4], "der Drummer hat die Steps geschrieben");
        let kit = pr.app().projekt().spuren[1].drumkit.clone().unwrap();
        assert_eq!(kit.klaenge.len(), 13, "die fehlenden elf Rollen kommen aus dem Kit des Stils dazu");
        assert_eq!(kit.klang(39).unwrap().sample.datei, "Druck Clap.wav", "eigene Klänge bleiben");
        assert_eq!(kit.klang(36).unwrap().sample.datei, "Rund Kick.wav");
        assert_eq!(kit.werk, None);
    }
    pr.rueckgaengig();
    assert_eq!(pr.muster(), von_hand, "Strg+Z holt das Muster von Hand zurück");
    assert_eq!(pr.app().projekt().spuren[1].drumkit.as_ref().unwrap().klaenge.len(), 2);
}

/// Spur mit Plugin-Instrument: Der Drummer schreibt Noten, die Spur bekommt kein Drum-Kit.
#[test]
fn stil_auf_plugin_spur() {
    let mut pr = aufbauen();
    pr.h.state_mut().einstellen(|p, _, _| {
        let s = p.spur_hinzufuegen("Kontakt", SpurArt::Midi);
        s.kanal.plugin_hinzufuegen(PluginFormat::Vst3, "/nicht/vorhanden/Kontakt.vst3", "test.kontakt", "Kontakt 8").instrument = true;
        p.spur_hinzufuegen("Gesang", SpurArt::Audio);
    });
    pr.schritte(4);
    pr.leiste_drummer();
    // auf die Audiospur: abgelehnt, nichts entsteht
    let (von, ziel) = (pr.stil(Stil::DrumAndBass), pr.in_spur(1, 4.0));
    pr.ziehen(von, ziel);
    assert!(pr.app().projekt().muster.is_empty() && pr.app().projekt().spuren[1].clips.is_empty());
    // auf die Spur mit dem Plugin
    let (von, ziel) = (pr.stil(Stil::DrumAndBass), pr.in_spur(0, 4.0) + vec2(3.0, 0.0));
    pr.ziehen(von, ziel);
    let p = pr.app().projekt();
    assert!(p.spuren[0].drumkit.is_none(), "kein Drum-Kit neben dem Plugin");
    assert_eq!(p.samples().count(), 0);
    let c = &p.spuren[0].clips[0];
    assert!(p.drummer_clip(c) && matches!(c.inhalt, ClipInhalt::Muster(_)));
    let noten = p.clip_noten(c).unwrap();
    // Drum & Bass: Snare (D1 = 38) auf 2 und 4, Kick (C1 = 36) auf der 1
    assert!(noten.iter().any(|n| n.tonhoehe == 36 && n.start == 0.0));
    assert!(noten.iter().any(|n| n.tonhoehe == 38 && n.start == 1.0) && noten.iter().any(|n| n.tonhoehe == 38 && n.start == 3.0));
    // die Zeilen im Editor heißen wie ihre Rolle
    assert_eq!(pr.muster().zeile_fuer_ton(38).unwrap().name, "Snare");
    assert!(pr.lage().feld.is_positive());
}

/// Der Versionsvergleich nennt die Bewegung am Drummer im Klartext (durch die echte App).
#[test]
fn klartext_im_versionsvergleich() {
    let mut pr = aufbauen();
    pr.leiste_drummer();
    let (von, ziel) = (pr.stil(Stil::House), pr.unter_den_spuren(0.0));
    pr.ziehen(von, ziel);
    let name = pr.muster().name;
    pr.h.state_mut().sitzung_mut().speichern(Some("Drummer angelegt")).unwrap();
    assert!(pr.app().sitzung().aenderungen().is_empty());
    // Punkt nach rechts ziehen (gleiche Höhe), Hats aus
    let feld = pr.lage().feld;
    let punkt = pr.lage().punkt;
    pr.ziehen(punkt, pos2(feld.max.x - 14.0, punkt.y));
    pr.klick(pr.lage().schalter[2].center());
    assert_eq!(pr.app().sitzung().aenderungen(), vec![format!("Drummer ‚{name}‘: komplexer, Hats aus")]);
    // neue Version, dann „Von Hand weiter“: ein Satz (die Steps klingen wie vorher)
    pr.h.state_mut().sitzung_mut().speichern(Some("Hats aus")).unwrap();
    pr.klick_auf("Von Hand weiter");
    assert_eq!(pr.app().sitzung().aenderungen(), vec![format!("Muster ‚{name}‘: Drummer abgeschaltet, von Hand weiter")]);
}
