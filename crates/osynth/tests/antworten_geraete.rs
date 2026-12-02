//! Stevens Antworten vom 1.12.2026 zu den eigenen Geräten (Auftrag 0282), durch das echte
//! Programm: echte App, Engine ohne Audio-Gerät (nie hörbar), simulierte Maus und Tastatur.
//!
//! * **ge-06:** Ein einfacher Klick auf den Insert eines eigenen Geräts (Kanal-EQ, Kompressor)
//!   im Kanalzug des Mixers öffnet sein Fenster, wie bei fremden Plugins. Der Umgehen-Knopf,
//!   der Rechtsklick und ein Ziehen über den Insert öffnen es nicht.
//! * **ge-17:** Wechselt die Art eines EQ-Bands mitten in der Wiedergabe (per Automation und
//!   per Klick im Geräte-Fenster), überblendet das Band vom alten auf das neue Filter: Der
//!   Pegel fällt dazwischen nicht ein. Was die App abspielt, gleicht dem Export, und nach
//!   Sichern, Beenden und Neu-Öffnen klingt der Export Bit für Bit gleich.
//! * **ge-16:** Ein dynamisches Band mit automatischer Schwelle bearbeitet einen ausgehaltenen
//!   Ton mit etwa der halben Dynamik (die Schwelle liegt 6 dB unter dem Durchschnitt), in der
//!   Wiedergabe der App wie im Export und nach dem Neu-Öffnen.
mod pruefhilfe;
use eframe::egui::{Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::kittest::Queryable;
use osynth::eigen;
use osynth_engine::Befehl;
use osynth_modell::*;
use pruefhilfe::*;

/// Fläche des ersten Elements mit dieser Beschriftung.
fn flaeche(a: &mut Pr, name: &str) -> Rect {
    a.h.step();
    a.h.query_all_by_label(name).next().map(|n| n.rect()).unwrap_or_else(|| panic!("„{name}“ fehlt"))
}

/// Audiospur mit Kanal-EQ und Kompressor; liefert die Mitten der beiden Inserts im Kanalzug
/// des Mixers, die linke Kante der Inserts und die IDs der Geräte.
fn mixer_mit_geraeten(a: &mut Pr) -> (Pos2, Pos2, f32, String, String) {
    a.spur("Audiospur");
    a.h.state_mut().einstellen(|p, _, _| {
        p.spuren[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
        p.spuren[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
    });
    a.schritte(4);
    let g = &a.projekt().spuren[0].kanal.geraete;
    let (eq, komp) = (g[0].id.clone(), g[1].id.clone());
    // die Inserts stehen unter der EQ-Vorschau: 5 Punkte Abstand, 19 hoch, 5 Abstand
    let feld = flaeche(a, "Kanal-EQ öffnen");
    let erster = pos2(feld.center().x + 10.0, feld.bottom() + 5.0 + 9.5);
    (erster, erster + vec2(0.0, 24.0), feld.left(), eq, komp)
}

#[test]
fn ge06_ein_klick_auf_den_insert_oeffnet_das_fenster() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let (insert_eq, insert_komp, _, eq, komp) = mixer_mit_geraeten(&mut a);
    assert!(!eigen::ist_offen(&a.h.ctx, &eq) && !eigen::ist_offen(&a.h.ctx, &komp));

    // Kanal-EQ: ein Klick, das Fenster ist da
    a.klick(insert_eq);
    assert!(eigen::ist_offen(&a.h.ctx, &eq), "ein Klick auf den Insert des Kanal-EQ öffnet sein Fenster nicht");
    assert!(!eigen::ist_offen(&a.h.ctx, &komp));
    assert!(a.gibt_es("Kanal-EQ Display"), "das Fenster des Kanal-EQ zeigt sein Display");
    a.klick_auf("Fenster schließen");
    assert!(!eigen::ist_offen(&a.h.ctx, &eq));

    // Kompressor: ein Klick, das Fenster ist da; der EQ bleibt zu
    a.klick(insert_komp);
    assert!(eigen::ist_offen(&a.h.ctx, &komp), "ein Klick auf den Insert des Kompressors öffnet sein Fenster nicht");
    assert!(!eigen::ist_offen(&a.h.ctx, &eq));
    a.klick_auf("Fenster schließen");
    assert!(!eigen::ist_offen(&a.h.ctx, &komp));

    // ein Doppelklick (zwei Klicks kurz hintereinander) lässt das Fenster offen
    a.doppelklick(insert_eq);
    assert!(eigen::ist_offen(&a.h.ctx, &eq), "nach einem Doppelklick ist das Fenster wieder zu");
    // das Projekt hat sich durch das Öffnen nicht geändert
    let g = &a.projekt().spuren[0].kanal.geraete;
    assert!(g.len() == 2 && !g[0].umgangen && !g[1].umgangen);
}

#[test]
fn ge06_umgehen_rechtsklick_und_ziehen_oeffnen_nichts() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let (insert_eq, insert_komp, links, eq, komp) = mixer_mit_geraeten(&mut a);
    let zu = |a: &Pr| !eigen::ist_offen(&a.h.ctx, &eq) && !eigen::ist_offen(&a.h.ctx, &komp);
    let umgangen = |a: &Pr| (a.projekt().spuren[0].kanal.geraete[0].umgangen, a.projekt().spuren[0].kanal.geraete[1].umgangen);

    // Umgehen-Knopf links im Insert (erscheint beim Überfahren): schaltet um, öffnet nichts
    for (insert, erwartet) in [(insert_eq, (true, false)), (insert_komp, (true, true))] {
        let knopf = pos2(links + 8.0, insert.y);
        a.hin(knopf);
        a.klick(knopf);
        assert_eq!(umgangen(&a), erwartet, "der Umgehen-Knopf im Insert schaltet nicht");
        assert!(zu(&a), "der Umgehen-Knopf öffnet das Fenster");
    }
    // und wieder zurück
    for insert in [insert_eq, insert_komp] {
        a.klick(pos2(links + 8.0, insert.y));
    }
    assert_eq!(umgangen(&a), (false, false));
    assert!(zu(&a));

    // Rechtsklick: Kontextmenü, kein Fenster; „Umgehen“ darin wirkt, ohne zu öffnen
    a.rechtsklick(insert_komp);
    assert!(a.gibt_es("Entfernen"), "das Kontextmenü des Inserts fehlt");
    assert!(zu(&a), "der Rechtsklick öffnet das Fenster");
    a.klick_auf("Umgehen");
    assert_eq!(umgangen(&a), (false, true), "„Umgehen“ im Kontextmenü wirkt nicht");
    assert!(zu(&a), "„Umgehen“ im Kontextmenü öffnet das Fenster");
    a.h.state_mut().einstellen(|p, _, _| p.spuren[0].kanal.geraete[1].umgangen = false);
    a.schritte(4);

    // Ziehen: auf dem Insert drücken, wegziehen (im Insert und aus dem Kanalzug hinaus) ist kein
    // Klick, öffnet nichts und lässt die Kette unverändert
    for ziel in [insert_eq + vec2(-30.0, 0.0), insert_eq + vec2(260.0, 90.0)] {
        a.ziehen(insert_eq, ziel);
        assert!(zu(&a), "Ziehen vom Insert nach {ziel:?} öffnet das Fenster");
    }
    let g = &a.projekt().spuren[0].kanal.geraete;
    assert_eq!((g.len(), g[0].eigen_art(), g[1].eigen_art()), (2, Some(EigenArt::KanalEq), Some(EigenArt::Kompressor)), "Ziehen neben den Kanal hat die Kette verändert");
    // Auf den Nachbar-Insert ziehen sortiert um (OSY-96), öffnet aber ebenfalls kein Fenster
    a.ziehen(insert_eq, insert_komp);
    assert!(zu(&a), "Umsortieren per Ziehen öffnet das Fenster");
    let g = &a.projekt().spuren[0].kanal.geraete;
    assert_eq!((g.len(), g[0].eigen_art(), g[1].eigen_art()), (2, Some(EigenArt::Kompressor), Some(EigenArt::KanalEq)), "Ziehen auf den Nachbar-Insert sortiert nicht um (OSY-96)");
    // lange gehalten und dann losgelassen (kein Klick mehr): nichts
    a.hin(insert_komp);
    a.maus(insert_komp, PointerButton::Primary, true, Modifiers::NONE);
    a.schritte(70);
    a.maus(insert_komp, PointerButton::Primary, false, Modifiers::NONE);
    a.schritte(24);
    assert!(zu(&a), "langes Halten auf dem Insert öffnet das Fenster");
    let g = &a.projekt().spuren[0].kanal.geraete;
    assert_eq!((g.len(), g[0].eigen_art(), g[1].eigen_art()), (2, Some(EigenArt::Kompressor), Some(EigenArt::KanalEq)), "langes Halten hat die Kette verändert");
}

// ---------------------------------------------------------------------------
// ge-16 und ge-17: Klang durch die App, gegen den Export und über das Neu-Öffnen
// ---------------------------------------------------------------------------

/// Spitze des Tons, mit dem die Tests rechnen
const AMP: f64 = 0.1;

fn lesen(pfad: &std::path::Path) -> Vec<f32> {
    hound::WavReader::open(pfad).unwrap().samples::<f32>().map(|s| s.unwrap()).collect()
}

/// Audiospur mit einem Sinus von 1 kHz (7,37 s, kein Tempo-Vorschlag, keine Nachfrage) und einem
/// Kanal-EQ; `band` stellt ihn ein. Metronom aus. Liefert die ID des EQ.
fn ton_mit_eq(a: &mut Pr, band: impl FnOnce(&mut EigenGeraet) + 'static) -> String {
    let ton = a.wurzel.join("ton.wav");
    wav_sinus(&ton, 1000.0, AMP, 7.37);
    a.h.state().importieren(vec![ton]);
    a.bis(10.0, "Import", |x| x.projekt().spuren.len() == 1 && x.projekt().spuren[0].clips.len() == 1);
    a.h.state_mut().einstellen(move |p, _, _| {
        p.metronom.an = false;
        let g = p.spuren[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
        band(g.eigen.as_mut().unwrap());
    });
    a.schritte(6);
    a.projekt().spuren[0].kanal.geraete[0].id.clone()
}

/// Pegel des linken Kanals in dB gegen die Spitze des Tons, je Millisekunde (eine Periode von
/// 1 kHz bei 48 kHz), für die Sekunden `von..bis`. `stereo`: Samples liegen L, R, L, R …
fn huelle_db(stereo: &[f32], von: f64, bis: f64) -> Vec<f64> {
    let (a, b) = ((von * SR as f64) as usize, (bis * SR as f64) as usize);
    (a..b)
        .step_by(48)
        .map(|i| {
            let q: f64 = (i..i + 48).map(|k| (stereo[2 * k] as f64).powi(2)).sum::<f64>() / 48.0;
            20.0 * ((2.0 * q).sqrt() / AMP).max(1e-12).log10()
        })
        .collect()
}

fn tief_hoch(h: &[f64]) -> (f64, f64) {
    (h.iter().copied().fold(f64::INFINITY, f64::min), h.iter().copied().fold(f64::NEG_INFINITY, f64::max))
}

/// Die App spielt von Anfang an `sekunden` lang (Leertaste), wird beendet, und ihr Mitschnitt
/// kommt so zurück, dass Sample 0 der Anfang der Wiedergabe ist (wie im Export). Der Versatz
/// wird an `export` gesucht: Die 100 ms ab `anker_s` müssen am besten passen. Dort muss sich
/// etwas ändern (ein Dauerton allein passt bei jedem Versatz um ganze Perioden).
fn abspielen_und_mitschnitt(mut a: Pr, sekunden: f64, export: &[f32], anker_s: f64) -> (Vec<f32>, std::path::PathBuf) {
    a.taste(Key::Enter, Modifiers::NONE);
    a.taste(Key::Space, Modifiers::NONE);
    a.bis(5.0, "Wiedergabe", |x| x.status().spielt);
    a.warten(sekunden + 0.5);
    assert!(a.app().status().spielt, "die Wiedergabe läuft durch");
    a.taste(Key::Space, Modifiers::NONE);
    a.bis(5.0, "Stop", |x| !x.status().spielt);
    let wurzel = a.beenden();
    let mit = lesen(&wurzel.join("mitschnitt.wav"));
    let erster = mit.chunks(2).position(|c| c[0] != 0.0 || c[1] != 0.0).expect("der Mitschnitt enthält Ton");
    let export_erster = export.chunks(2).position(|c| c[0] != 0.0 || c[1] != 0.0).unwrap();
    let grob = erster.saturating_sub(export_erster);
    let anker = (anker_s * SR as f64) as usize;
    let fehler = |v: usize| (anker..anker + 4800).map(|i| (mit[2 * (i + v)] - export[2 * i]).abs()).fold(0f32, f32::max);
    let versatz = (grob.saturating_sub(2048)..grob + 2048).min_by(|x, y| fehler(*x).total_cmp(&fehler(*y))).unwrap();
    (mit[2 * versatz..].to_vec(), wurzel)
}

/// Größte Abweichung zwischen Mitschnitt und Export in den Sekunden `von..bis`, als Anteil der
/// Spitze des Exports dort.
fn abweichung(mit: &[f32], export: &[f32], von: f64, bis: f64) -> f32 {
    let (a, b) = (2 * (von * SR as f64) as usize, 2 * (bis * SR as f64) as usize);
    let groesste = (a..b).map(|i| (mit[i] - export[i]).abs()).fold(0f32, f32::max);
    groesste / spitze(&export[a..b])
}

#[test]
fn ge17_art_wechselt_in_der_wiedergabe_ohne_einbruch() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    // Glocke bei 1 kHz mit +12 dB auf dem Ton; bei Schlag 4 (2 s) schaltet die Automation die Art
    // auf Höhen-Shelf (+6 dB bei 1 kHz). Vor ge-17 fiel der Pegel dazwischen auf 0 dB.
    let eq = ton_mit_eq(&mut a, |e| {
        assert!(e.setzen(eq_param::band(0, eq_param::BENUTZT), 1.0) && e.setzen(eq_param::band(0, eq_param::FREQUENZ), 1000.0));
        assert!(e.setzen(eq_param::band(0, eq_param::GAIN), 12.0) && e.setzen(eq_param::band(0, eq_param::Q), 1.0));
    });
    let art = param_bereich(EigenArt::KanalEq, eq_param::band(0, eq_param::TYP)).unwrap();
    let (glocke, shelf) = (art.normiert(EqTyp::Glocke as u8 as f64), art.normiert(EqTyp::HoehenRegal as u8 as f64));
    let ziel = AutomationsZiel::Parameter { plugin: eq.clone(), param: eq_param::band(0, eq_param::TYP) };
    a.h.state_mut().einstellen(move |p, _, _| {
        p.spuren[0].kanal.automation.kurve_oder_neu(&ziel).punkte = vec![Punkt::neu(0.0, glocke), Punkt::neu(4.0, glocke), Punkt::neu(4.0, shelf)];
    });
    a.schritte(6);
    a.sichern();
    let projekt = a.projekt().clone();
    a.app().engine().unwrap().befehl(Befehl::KopfhoererModus { an: false, deckel_db: 0.0 });

    // Export: vorher +12 dB, nachher +6 dB, dazwischen kein Einbruch und keine Überhöhung
    let export = a.export("export.wav", 0.0, 12.0);
    let pruefen = |name: &str, x: &[f32]| {
        let (vor, _) = tief_hoch(&huelle_db(x, 1.0, 1.5));
        let (nach, _) = tief_hoch(&huelle_db(x, 3.0, 3.5));
        let (tief, hoch) = tief_hoch(&huelle_db(x, 1.5, 3.0));
        eprintln!("{name}: vorher {vor:.2} dB, nachher {nach:.2} dB, dazwischen {tief:.2} … {hoch:.2} dB");
        assert!((vor - 12.0).abs() < 0.1 && (nach - 6.0).abs() < 0.1, "{name}: vorher {vor:.2} dB (soll +12), nachher {nach:.2} dB (soll +6)");
        assert!(tief > 6.0 - 0.3, "{name}: Pegeleinbruch beim Wechsel der Art, bis {tief:.2} dB");
        assert!(hoch < 12.0 + 0.3, "{name}: Überhöhung beim Wechsel der Art, bis {hoch:.2} dB");
        // der Wechsel dauert die 10 ms der Überblendung, nicht länger: höchstens 12 Fenster von
        // 1 ms liegen zwischen den beiden Pegeln
        let unterwegs = huelle_db(x, 1.5, 3.0).iter().filter(|v| **v > 6.1 && **v < 11.9).count();
        assert!((3..=12).contains(&unterwegs), "{name}: der Wechsel dauert {unterwegs} ms");
    };
    pruefen("Export", &export);

    // Wiedergabe der App: dasselbe Signal wie der Export
    // (Anker: die 100 ms um den Wechsel der Art; Schlag 4 liegt je nach Projekttempo um 2 s)
    let wechsel = 1.5 + huelle_db(&export, 1.5, 3.0).iter().position(|v| *v < 11.9).expect("der Wechsel liegt zwischen 1,5 und 3 s") as f64 / 1000.0;
    eprintln!("Wechsel der Art im Export bei {wechsel:.3} s");
    let (mit, wurzel) = abspielen_und_mitschnitt(a, 4.0, &export, wechsel - 0.05);
    pruefen("Wiedergabe der App", &mit);
    let d = abweichung(&mit, &export, 0.5, 3.8);
    eprintln!("Wiedergabe gegen Export: größte Abweichung {d:e} der Spitze");
    assert!(d < 1e-3, "die Wiedergabe der App weicht vom Export ab: {d:e} der Spitze");

    // Neu öffnen (zweiter Programmstart im selben Ordner): gleiches Projekt, gleicher Export
    let b = starten(&wurzel);
    assert_eq!(*b.projekt(), projekt, "nach dem Neu-Öffnen ist das Projekt ein anderes");
    let nochmal = b.export("export2.wav", 0.0, 12.0);
    assert!(nochmal == export, "der Export nach dem Neu-Öffnen klingt anders");
}

#[test]
fn ge17_art_per_klick_im_fenster_waehrend_der_wiedergabe() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let eq = ton_mit_eq(&mut a, |e| {
        assert!(e.setzen(eq_param::band(0, eq_param::BENUTZT), 1.0) && e.setzen(eq_param::band(0, eq_param::FREQUENZ), 1000.0));
        assert!(e.setzen(eq_param::band(0, eq_param::GAIN), 12.0) && e.setzen(eq_param::band(0, eq_param::Q), 1.0));
    });
    a.app().engine().unwrap().befehl(Befehl::KopfhoererModus { an: false, deckel_db: 0.0 });
    // Fenster über den Insert im Mixer öffnen (ein Klick, ge-06), Band wählen
    let feld = flaeche(&mut a, "Kanal-EQ öffnen");
    a.klick(pos2(feld.center().x + 10.0, feld.bottom() + 5.0 + 9.5));
    assert!(eigen::ist_offen(&a.h.ctx, &eq), "der Klick auf den Insert öffnet das Fenster nicht");
    a.klick_auf("Band 1");
    assert!(a.gibt_es("Art: Glocke"), "das Band-Bedienfeld fehlt");

    a.taste(Key::Enter, Modifiers::NONE);
    a.taste(Key::Space, Modifiers::NONE);
    a.bis(5.0, "Wiedergabe", |x| x.status().spielt);
    a.warten(1.2);
    // mitten in der Wiedergabe: Art auf Höhen-Shelf, etwas später die Flanke auf 48 dB/Okt
    a.klick_auf("Art: Glocke");
    a.klick_auf("Höhen-Shelf");
    let b = a.projekt().spuren[0].kanal.geraete[0].eigen.clone();
    let Some(EigenGeraet::KanalEq(e)) = b else { panic!("kein Kanal-EQ") };
    assert_eq!(e.baender[0].typ, EqTyp::HoehenRegal, "die Art hat sich nicht geändert");
    a.warten(0.8);
    a.klick_auf("Flanke: 12 dB/Okt");
    a.klick_auf("48 dB/Okt");
    a.warten(1.5);
    assert!(a.app().status().spielt, "die Wiedergabe läuft durch");
    a.taste(Key::Space, Modifiers::NONE);
    a.bis(5.0, "Stop", |x| !x.status().spielt);
    let Some(EigenGeraet::KanalEq(e)) = a.projekt().spuren[0].kanal.geraete[0].eigen.clone() else { panic!("kein Kanal-EQ") };
    assert_eq!((e.baender[0].typ, e.baender[0].flanke), (EqTyp::HoehenRegal, 48));
    let wurzel = a.beenden();
    let mit = lesen(&wurzel.join("mitschnitt.wav"));

    // Der Ton spielt gut 3 s. Die Hüllkurve beginnt bei +12 dB (Glocke), endet bei +6 dB (Shelf
    // an seiner Eckfrequenz, auch mit 48 dB/Okt) und fällt dazwischen nie unter +6 dB: Früher
    // ging sie bei jedem der beiden Wechsel für 10 ms auf 0 dB.
    let erster = mit.chunks(2).position(|c| c[0] != 0.0 || c[1] != 0.0).expect("der Mitschnitt enthält Ton");
    let letzter = mit.chunks(2).rposition(|c| c[0] != 0.0 || c[1] != 0.0).unwrap();
    let ton = &mit[2 * erster..2 * letzter];
    let dauer = ton.len() as f64 / 2.0 / SR as f64;
    assert!(dauer > 3.0, "nur {dauer:.2} s Ton im Mitschnitt");
    // die letzten 0,3 s bleiben außen vor (Stop blendet aus)
    let (vor, _) = tief_hoch(&huelle_db(ton, 0.5, 0.9));
    let (nach, _) = tief_hoch(&huelle_db(ton, dauer - 0.8, dauer - 0.3));
    let (tief, hoch) = tief_hoch(&huelle_db(ton, 0.5, dauer - 0.3));
    eprintln!("Klick während der Wiedergabe: vorher {vor:.2} dB, nachher {nach:.2} dB, dazwischen {tief:.2} … {hoch:.2} dB");
    assert!((vor - 12.0).abs() < 0.1 && (nach - 6.0).abs() < 0.1, "vorher {vor:.2} dB (soll +12), nachher {nach:.2} dB (soll +6)");
    // (0,3 dB unter +6 dB: Zwischen Shelf mit 12 und mit 48 dB/Okt liegen an der Eckfrequenz
    // einige zehn Grad Phase, die Blende mischt dort etwas leiser)
    assert!(tief > 6.0 - 1.0, "Pegeleinbruch beim Umschalten während der Wiedergabe: bis {tief:.2} dB");
    assert!(hoch < 12.0 + 0.3, "Überhöhung beim Umschalten: bis {hoch:.2} dB");
}

#[test]
fn ge16_automatische_schwelle_bearbeitet_den_gleichmaessigen_ton() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    // dynamische Glocke bei 1 kHz, Dynamik −8 dB, Schwelle automatisch, auf einem ausgehaltenen Ton.
    // ge-16 gilt dem Detektor von vor OSY-59: Das Band steht deshalb ausdrücklich im Modus
    // „Klassisch“ (neue Bänder haben seit Paket Q2 den Modus „Band“ mit der Kennlinie des
    // Vorbilds; dort regelt ein gleichmäßiger Ton mit der vollen Dynamik).
    ton_mit_eq(&mut a, |e| {
        assert!(e.setzen(eq_param::band(0, eq_param::BENUTZT), 1.0) && e.setzen(eq_param::band(0, eq_param::FREQUENZ), 1000.0));
        assert!(e.setzen(eq_param::band_ext(0, eq_param::DYN_MODUS), DynModus::Klassisch as u8 as f64));
        assert!(e.setzen(eq_param::band(0, eq_param::DYNAMIK), -8.0) && e.setzen(eq_param::band(0, eq_param::SCHWELLE_AUTO), 1.0));
        // ge-16 gilt dem klassischen Dynamik-Entwurf (Bänder aus Projekten vor OSY-59). Neue
        // Bänder rechnen im Modus „Band“ wie am Vorbild gemessen: Dort bekommt ein gleichmäßiger
        // Ton die volle Dynamik (`docs/messungen/messplatz/q2-eq-dynamik/bericht.md`).
        assert!(e.setzen(eq_param::band_ext(0, eq_param::DYN_MODUS), 0.0));
    });
    a.sichern();
    let projekt = a.projekt().clone();
    a.app().engine().unwrap().befehl(Befehl::KopfhoererModus { an: false, deckel_db: 0.0 });
    let export = a.export("export.wav", 0.0, 12.0);
    // Die Schwelle liegt 6 dB unter dem Durchschnitt: Der gleichmäßige Ton bekommt die halbe
    // Dynamik, −4 dB. Vorher (Schwelle auf dem Durchschnitt) waren es −0,5 dB.
    let pruefen = |name: &str, x: &[f32]| {
        let (tief, hoch) = tief_hoch(&huelle_db(x, 1.5, 3.5));
        eprintln!("{name}: Pegel des Tons {tief:.2} … {hoch:.2} dB (Dynamik −8 dB)");
        assert!(tief > -8.0 * 0.6 && hoch < -8.0 * 0.4, "{name}: der gleichmäßige Ton liegt bei {tief:.2} … {hoch:.2} dB statt bei 40 bis 60 % von −8 dB");
    };
    pruefen("Export", &export);
    // (Anker: die ersten 100 ms, in denen das Band anspricht und der Pegel um 4 dB fällt)
    let (mit, wurzel) = abspielen_und_mitschnitt(a, 4.0, &export, 0.02);
    pruefen("Wiedergabe der App", &mit);
    let d = abweichung(&mit, &export, 0.3, 3.8);
    eprintln!("Wiedergabe gegen Export: größte Abweichung {d:e} der Spitze");
    assert!(d < 1e-3, "die Wiedergabe der App weicht vom Export ab: {d:e} der Spitze");
    let b = starten(&wurzel);
    assert_eq!(*b.projekt(), projekt, "nach dem Neu-Öffnen ist das Projekt ein anderes");
    assert!(b.export("export2.wav", 0.0, 12.0) == export, "der Export nach dem Neu-Öffnen klingt anders");
}
