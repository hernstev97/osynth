//! Der Erzeuger: gleiche Eingaben ergeben dasselbe Muster, das Feld wirkt in die
//! richtige Richtung und stetig, Gruppen lassen sich abschalten, Fills stehen nur
//! an Phrasenenden.

use std::collections::BTreeSet;

use osynth_drummer::{
    ANSCHLAG_NEUTRAL, DrumMuster, DrummerEinstellungen, DrummerFehler, Gruppe, MAX_TAKTE, Phrase,
    Rolle, Schrittweite, Stil, Taktart, erzeuge,
};

const VIER_VIERTEL: Taktart = Taktart::VIER_VIERTEL;

fn muster(e: &DrummerEinstellungen, takte: u32) -> DrumMuster {
    erzeuge(e, takte, VIER_VIERTEL).unwrap()
}

/// Alle Stile × Grundmuster × einige Saaten, mit Fills an jedem Phrasenende.
fn grundlagen() -> Vec<DrummerEinstellungen> {
    let mut alle = Vec::new();
    for stil in Stil::ALLE {
        for gm in 0..stil.grundmuster_namen().len() {
            for saat in [1, 7, 1234] {
                let mut e = DrummerEinstellungen::fuer_stil(stil);
                e.grundmuster = Some(gm as u8);
                e.saat = saat;
                e.fills.haeufigkeit = 1.0;
                e.ghosts = 0.6;
                alle.push(e);
            }
        }
    }
    alle
}

/// Eine Rolle fürs Vergleichen: offene und geschlossene Hat zählen als eine, weil
/// die offene die geschlossene auf demselben Step ersetzt.
fn platz(rolle: Rolle) -> Rolle {
    if rolle == Rolle::HatOffen {
        Rolle::HatZu
    } else {
        rolle
    }
}

/// Alle Schläge als Menge (Rolle, Step).
fn schlaege(m: &DrumMuster) -> BTreeSet<(Rolle, usize)> {
    m.zeilen
        .iter()
        .flat_map(|z| z.schlaege().map(|(i, _)| (platz(z.rolle), i)))
        .collect()
}

/// Zahl der Steps, die sich zwischen zwei Mustern unterscheiden (an/aus).
fn unterschiede(a: &DrumMuster, b: &DrumMuster) -> usize {
    schlaege(a).symmetric_difference(&schlaege(b)).count()
}

fn beschreibe(e: &DrummerEinstellungen) -> String {
    format!(
        "{} · Grundmuster {:?} · Saat {} · laut {:.2} · komplex {:.2}",
        e.stil.name(),
        e.grundmuster,
        e.saat,
        e.laut,
        e.komplex
    )
}

// ---------------------------------------------------------------------------
// Determinismus
// ---------------------------------------------------------------------------

#[test]
fn gleiche_einstellungen_und_saat_ergeben_dasselbe_muster() {
    for e in grundlagen() {
        for (laut, komplex) in [(0.1, 0.9), (0.5, 0.5), (0.93, 0.27)] {
            let mut e = e.clone();
            e.laut = laut;
            e.komplex = komplex;
            let a = muster(&e, 8);
            let b = muster(&e.clone(), 8);
            assert_eq!(a, b, "{}", beschreibe(&e));
        }
    }
}

#[test]
fn muster_uebersteht_speichern_und_laden_der_einstellungen() {
    for e in grundlagen() {
        let mut e = e;
        e.laut = 0.37;
        e.komplex = 0.81;
        e.swing = 0.23;
        e.percussion.menge = 0.9;
        e.kick.an = true;
        e.fills.phrase = Phrase::Acht;
        let json = serde_json::to_string(&e).unwrap();
        let geladen: DrummerEinstellungen = serde_json::from_str(&json).unwrap();
        assert_eq!(geladen, e);
        assert_eq!(muster(&geladen, 8), muster(&e, 8), "{}", beschreibe(&e));
    }
}

#[test]
fn einstellungen_lesen_fehlende_felder_mit_vorgaben() {
    let leer: DrummerEinstellungen = serde_json::from_str("{}").unwrap();
    assert_eq!(leer, DrummerEinstellungen::default());
    let nur_stil: DrummerEinstellungen = serde_json::from_str(r#"{"stil":"drum_and_bass"}"#).unwrap();
    assert_eq!(nur_stil.stil, Stil::DrumAndBass);
    assert_eq!(nur_stil.laut, 0.5);
    let teil: DrummerEinstellungen =
        serde_json::from_str(r#"{"stil":"trap","hats":{"an":false},"fills":{"groesse":1.0}}"#)
            .unwrap();
    assert!(!teil.hats.an);
    assert_eq!(teil.hats.menge, 0.5);
    assert_eq!(teil.fills.groesse, 1.0);
    assert_eq!(teil.fills.phrase, Phrase::Vier);
    // Die Schreibweise der Stile im Projekt, gleich der Kennung.
    for stil in Stil::ALLE {
        assert_eq!(serde_json::to_string(&stil).unwrap(), format!("\"{}\"", stil.kennung()));
    }
    for rolle in Rolle::ALLE {
        assert_eq!(serde_json::to_string(&rolle).unwrap(), format!("\"{}\"", rolle.kennung()));
    }
    let namen: Vec<String> = Stil::ALLE
        .iter()
        .map(|s| serde_json::to_string(s).unwrap())
        .collect();
    assert_eq!(
        namen,
        [
            "\"house\"",
            "\"tech_house\"",
            "\"techno\"",
            "\"trap\"",
            "\"drum_and_bass\"",
            "\"uk_garage\"",
            "\"hip_hop\"",
            "\"electro\""
        ]
    );
}

#[test]
fn neu_wuerfeln_aendert_das_muster() {
    for stil in Stil::ALLE {
        let mut e = DrummerEinstellungen::fuer_stil(stil);
        let verschieden: BTreeSet<String> = (1..=24)
            .map(|saat| {
                e.saat = saat;
                muster(&e, 4).als_text()
            })
            .collect();
        assert!(
            verschieden.len() >= 20,
            "{}: nur {} verschiedene Muster aus 24 Saaten",
            stil.name(),
            verschieden.len()
        );
        // Die Saat wählt auch das Grundmuster, wenn keins festgelegt ist.
        let grundmuster: BTreeSet<usize> = (1..=24)
            .map(|saat| {
                e.saat = saat;
                e.grundmuster_index()
            })
            .collect();
        assert_eq!(grundmuster.len(), stil.grundmuster_namen().len(), "{}", stil.name());
    }
}

#[test]
fn festes_grundmuster_bleibt_beim_wuerfeln() {
    let mut e = DrummerEinstellungen::fuer_stil(Stil::Techno);
    e.grundmuster = Some(2);
    for saat in 0..50 {
        e.saat = saat;
        assert_eq!(e.grundmuster_index(), 2);
    }
    // Zu große Werte laufen um, statt zu scheitern.
    e.grundmuster = Some(200);
    assert!(e.grundmuster_index() < Stil::Techno.grundmuster_namen().len());
    let _ = muster(&e, 2);
}

#[test]
fn laengeres_muster_beginnt_wie_das_kuerzere() {
    for e in grundlagen() {
        let kurz = muster(&e, 4);
        let lang = muster(&e, 12);
        for (zk, zl) in kurz.zeilen.iter().zip(&lang.zeilen) {
            assert_eq!(zk.rolle, zl.rolle);
            assert_eq!(zk.steps[..], zl.steps[..zk.steps.len()], "{}", beschreibe(&e));
        }
    }
}

// ---------------------------------------------------------------------------
// Form der Ausgabe
// ---------------------------------------------------------------------------

#[test]
fn ausgabe_passt_in_einen_step_sequencer() {
    for e in grundlagen() {
        for takte in [1, 3, 8] {
            let m = muster(&e, takte);
            assert_eq!(m.takte, takte);
            assert_eq!(m.taktart, VIER_VIERTEL);
            assert_eq!(m.schrittweite, e.stil.schrittweite());
            assert_eq!(m.steps_je_takt, 4 * m.schrittweite.steps_je_viertel() as usize);
            assert_eq!(m.laenge_in_schlaegen(), 4.0 * f64::from(takte));
            for z in &m.zeilen {
                assert_eq!(z.steps.len(), m.steps_gesamt(), "{}", z.rolle);
                for s in &z.steps {
                    assert!((1..=127).contains(&s.anschlag));
                    if !s.an {
                        assert_eq!(s.anschlag, ANSCHLAG_NEUTRAL);
                    }
                }
            }
            // Jede Rolle höchstens einmal.
            let rollen: BTreeSet<Rolle> = m.zeilen.iter().map(|z| z.rolle).collect();
            assert_eq!(rollen.len(), m.zeilen.len());
        }
    }
}

#[test]
fn swing_wird_nur_durchgereicht() {
    for stil in Stil::ALLE {
        let mut e = DrummerEinstellungen::fuer_stil(stil);
        assert_eq!(e.swing, stil.swing(), "Vorgabe ist der Swing des Stils");
        e.swing = 0.0;
        let gerade = muster(&e, 4);
        e.swing = 0.6;
        let geswingt = muster(&e, 4);
        assert_eq!(geswingt.swing, 0.6);
        assert_eq!(gerade.swing, 0.0);
        assert_eq!(gerade.zeilen, geswingt.zeilen, "{}: Swing ändert Steps", stil.name());
    }
}

#[test]
fn swing_position_fuers_vorhoeren() {
    let mut e = DrummerEinstellungen::fuer_stil(Stil::UkGarage);
    e.swing = 1.0;
    let m = muster(&e, 1);
    // Sechzehntel 0 und 2 (Achtel) bleiben, 1 und 3 rücken auf 2/3 der Achtel.
    assert_eq!(m.step_in_schlaegen_mit_swing(0), 0.0);
    assert_eq!(m.step_in_schlaegen_mit_swing(2), 0.5);
    assert!((m.step_in_schlaegen_mit_swing(1) - 0.5 * 2.0 / 3.0).abs() < 1e-9);
    assert!((m.step_in_schlaegen_mit_swing(3) - (0.5 + 0.5 * 2.0 / 3.0)).abs() < 1e-9);
    assert_eq!(m.step_in_schlaegen(1), 0.25);
    e.swing = 0.0;
    let m = muster(&e, 1);
    assert_eq!(m.step_in_schlaegen_mit_swing(1), 0.25);
}

#[test]
fn stil_wechsel_uebernimmt_den_swing_des_stils() {
    let e = DrummerEinstellungen::fuer_stil(Stil::Techno);
    assert_eq!(e.swing, 0.0);
    let mut e = e.mit_stil(Stil::UkGarage);
    assert_eq!(e.swing, Stil::UkGarage.swing());
    e.laut = 0.8;
    let e = e.mit_stil(Stil::House);
    assert_eq!(e.laut, 0.8, "das Feld bleibt beim Stilwechsel");
    assert_eq!(e.stil, Stil::House);
}

#[test]
fn andere_taktarten_werden_vereinfacht_oder_abgelehnt() {
    let e = DrummerEinstellungen::fuer_stil(Stil::House);
    let drei = erzeuge(&e, 4, Taktart::neu(3, 4)).unwrap();
    assert_eq!(drei.steps_je_takt, 12);
    assert_eq!(drei.steps_gesamt(), 48);
    // Kick weiter auf jeder Zählzeit.
    for takt in 0..4 {
        for z in 0..3 {
            assert!(drei.an(Rolle::Kick, takt * 12 + z * 4));
        }
    }
    let fuenf = erzeuge(&e, 2, Taktart::neu(5, 4)).unwrap();
    assert_eq!(fuenf.steps_je_takt, 20);
    for z in 0..5 {
        assert!(fuenf.an(Rolle::Kick, z * 4));
    }
    for (zaehler, nenner) in [(6, 8), (12, 8), (7, 8), (4, 2), (1, 4), (9, 4), (0, 4), (4, 0)] {
        let taktart = Taktart::neu(zaehler, nenner);
        assert_eq!(
            erzeuge(&e, 4, taktart),
            Err(DrummerFehler::TaktartNichtUnterstuetzt(taktart))
        );
        assert!(!taktart.unterstuetzt());
    }
    let meldung = DrummerFehler::TaktartNichtUnterstuetzt(Taktart::neu(6, 8)).to_string();
    assert!(meldung.contains("6/8"), "{meldung}");
}

#[test]
fn takte_und_werte_ausserhalb_werden_begrenzt() {
    let mut e = DrummerEinstellungen::fuer_stil(Stil::Trap);
    assert_eq!(muster(&e, 0).takte, 1);
    assert_eq!(muster(&e, 10_000).takte, MAX_TAKTE);

    // Unsinnige Werte: kein Absturz, Ergebnis wie am Rand des Bereichs.
    e.laut = 7.0;
    e.komplex = -3.0;
    e.ghosts = f32::NAN;
    e.swing = f32::INFINITY;
    e.hats.menge = f32::NEG_INFINITY;
    e.fills.haeufigkeit = 99.0;
    e.fills.groesse = f32::NAN;
    let wild = muster(&e, 4);
    let sauber = muster(&e.bereinigt(), 4);
    assert_eq!(wild, sauber);
    assert!((0.0..=1.0).contains(&wild.swing));
    let b = e.bereinigt();
    assert_eq!((b.laut, b.komplex, b.ghosts, b.fills.haeufigkeit), (1.0, 0.0, 0.0, 1.0));
}

#[test]
fn muster_laesst_sich_auf_ein_feineres_raster_legen() {
    let e = DrummerEinstellungen::fuer_stil(Stil::House);
    let m = muster(&e, 2);
    let fein = m.auf_schrittweite(Schrittweite::Zweiunddreissigstel).unwrap();
    assert_eq!(fein.steps_je_takt, 32);
    assert_eq!(fein.anzahl(), m.anzahl());
    for z in &m.zeilen {
        for (i, anschlag) in z.schlaege() {
            assert_eq!(fein.step(z.rolle, i * 2).anschlag, anschlag);
            assert!(fein.an(z.rolle, i * 2));
        }
    }
    assert_eq!(fein.auf_schrittweite(Schrittweite::Sechzehntel).unwrap(), m);
    // Achtel reichen für ein House-Muster mit Sechzehntel-Hats nicht.
    let mut voll = e.clone();
    voll.komplex = 1.0;
    assert!(muster(&voll, 2).auf_schrittweite(Schrittweite::Achtel).is_none());
    // Ein Trap-Muster mit 32stel-Rolls passt nicht auf Sechzehntel.
    let mut trap = DrummerEinstellungen::fuer_stil(Stil::Trap);
    trap.komplex = 1.0;
    assert!(muster(&trap, 4).auf_schrittweite(Schrittweite::Sechzehntel).is_none());
    trap.komplex = 0.0;
    trap.ghosts = 0.0;
    trap.fills.haeufigkeit = 0.0;
    assert!(muster(&trap, 4).auf_schrittweite(Schrittweite::Sechzehntel).is_some());
}

#[test]
fn text_zeigt_das_muster() {
    let mut e = DrummerEinstellungen::fuer_stil(Stil::House);
    e.grundmuster = Some(0);
    e.laut = 1.0;
    e.komplex = 0.0;
    e.fills.haeufigkeit = 0.0;
    let text = muster(&e, 1).als_text();
    let kick = text.lines().find(|l| l.starts_with("Kick")).unwrap();
    assert_eq!(kick, "Kick      |X... X... X... X...|");
    let clap = text.lines().find(|l| l.starts_with("Clap")).unwrap();
    assert_eq!(clap, "Clap      |.... X... .... X...|");
}

// ---------------------------------------------------------------------------
// Das Feld: komplex und laut
// ---------------------------------------------------------------------------

#[test]
fn mehr_komplex_ergibt_nie_weniger_schlaege() {
    for e in grundlagen() {
        for laut in [0.15, 0.5, 0.95] {
            let mut vorher: Option<(DrumMuster, f32)> = None;
            for schritt in 0..=20 {
                let mut e = e.clone();
                e.laut = laut;
                e.komplex = schritt as f32 / 20.0;
                let m = muster(&e, 8);
                if let Some((alt, alt_komplex)) = &vorher {
                    let fehlend: Vec<_> = schlaege(alt).difference(&schlaege(&m)).copied().collect();
                    assert!(
                        fehlend.is_empty(),
                        "{}: von komplex {alt_komplex} nach {} verschwinden {fehlend:?}",
                        beschreibe(&e),
                        e.komplex
                    );
                    assert!(m.anzahl() >= alt.anzahl());
                }
                vorher = Some((m, e.komplex));
            }
        }
    }
}

#[test]
fn komplex_macht_deutlich_dichter() {
    for e in grundlagen() {
        let mut einfach = e.clone();
        einfach.komplex = 0.0;
        let mut komplex = e.clone();
        komplex.komplex = 1.0;
        let (a, b) = (muster(&einfach, 8).anzahl(), muster(&komplex, 8).anzahl());
        assert!(
            b as f64 >= a as f64 * 1.5,
            "{}: einfach {a} Schläge, komplex {b}",
            beschreibe(&e)
        );
    }
}

#[test]
fn komplex_bringt_synkopen_und_ghost_notes() {
    for e in grundlagen() {
        let mut e = e.clone();
        e.fills.haeufigkeit = 0.0;
        e.ghosts = 0.8;
        let zaehle = |komplex: f32| {
            let mut e = e.clone();
            e.komplex = komplex;
            let m = muster(&e, 8);
            let je_viertel = m.schrittweite.steps_je_viertel() as usize;
            // Synkopen: Kick-Schläge, die nicht auf einer Zählzeit liegen.
            let synkopen = m
                .zeile(Rolle::Kick)
                .unwrap()
                .schlaege()
                .filter(|(i, _)| i % je_viertel != 0)
                .count();
            // Ghost-Notes: leise Snare-Schläge.
            let ghosts = m
                .zeile(Rolle::Snare)
                .unwrap()
                .schlaege()
                .filter(|(_, a)| *a < 60)
                .count();
            (synkopen, ghosts)
        };
        let (syn_einfach, ghost_einfach) = zaehle(0.0);
        let (syn_komplex, ghost_komplex) = zaehle(1.0);
        assert!(
            syn_komplex > syn_einfach,
            "{}: Synkopen {syn_einfach} → {syn_komplex}",
            beschreibe(&e)
        );
        assert!(
            ghost_komplex > ghost_einfach,
            "{}: Ghost-Notes {ghost_einfach} → {ghost_komplex}",
            beschreibe(&e)
        );
    }
}

#[test]
fn ghost_regler_steuert_die_ghost_notes() {
    for e in grundlagen() {
        let mut e = e.clone();
        e.fills.haeufigkeit = 0.0;
        e.komplex = 0.6;
        let leise_snare = |ghosts: f32| {
            let mut e = e.clone();
            e.ghosts = ghosts;
            let m = muster(&e, 8);
            (
                m.zeile(Rolle::Snare).unwrap().schlaege().filter(|(_, a)| *a < 60).count(),
                m,
            )
        };
        let (ohne, m_ohne) = leise_snare(0.0);
        let (halb, _) = leise_snare(0.5);
        let (voll, m_voll) = leise_snare(1.0);
        assert_eq!(ohne, 0, "{}: Ghost-Notes trotz Regler auf 0", beschreibe(&e));
        assert!(halb <= voll && voll >= 4, "{}: {ohne} / {halb} / {voll}", beschreibe(&e));
        // Der Regler nimmt nichts weg, was ohne ihn schon da war.
        assert!(schlaege(&m_ohne).is_subset(&schlaege(&m_voll)));
    }
}

#[test]
fn mehr_laut_macht_nie_leiser() {
    for e in grundlagen() {
        for komplex in [0.1, 0.5, 0.9] {
            let mut vorher: Option<DrumMuster> = None;
            for schritt in 0..=20 {
                let mut e = e.clone();
                e.komplex = komplex;
                e.laut = schritt as f32 / 20.0;
                let m = muster(&e, 8);
                if let Some(alt) = &vorher {
                    // Kein Schlag verschwindet, keiner wird leiser.
                    assert!(
                        schlaege(alt).is_subset(&schlaege(&m)),
                        "{}: Schläge verschwinden mit mehr laut",
                        beschreibe(&e)
                    );
                    for z in &alt.zeilen {
                        for (i, anschlag_alt) in z.schlaege() {
                            let neu = m.step(z.rolle, i);
                            // Geschlossene Hat kann zur offenen geworden sein.
                            let neu = if neu.an { neu } else { m.step(Rolle::HatOffen, i) };
                            assert!(neu.an);
                            assert!(
                                neu.anschlag >= anschlag_alt,
                                "{}: {} Step {i} wird leiser ({anschlag_alt} → {})",
                                beschreibe(&e),
                                z.rolle,
                                neu.anschlag
                            );
                        }
                    }
                    assert!(m.anschlag_summe() >= alt.anschlag_summe());
                }
                vorher = Some(m);
            }
        }
    }
}

#[test]
fn laut_hebt_den_anschlag_deutlich_und_holt_instrumente_dazu() {
    for e in grundlagen() {
        let mut leise = e.clone();
        leise.laut = 0.0;
        let mut laut = e.clone();
        laut.laut = 1.0;
        let (ml, mh) = (muster(&leise, 8), muster(&laut, 8));
        let mittel = |m: &DrumMuster, rolle: Rolle| {
            let z = m.zeile(rolle).unwrap();
            z.schlaege().map(|(_, a)| f64::from(a)).sum::<f64>() / z.anzahl().max(1) as f64
        };
        assert!(
            mittel(&mh, Rolle::Kick) >= mittel(&ml, Rolle::Kick) + 35.0,
            "{}: Kick leise {:.0}, laut {:.0}",
            beschreibe(&e),
            mittel(&ml, Rolle::Kick),
            mittel(&mh, Rolle::Kick)
        );
        let lauteste = |m: &DrumMuster| {
            m.zeile(Rolle::Kick).unwrap().schlaege().map(|(_, a)| a).max().unwrap()
        };
        assert!(lauteste(&mh) >= 124, "laute Kick schlägt fast voll an: {}", lauteste(&mh));
        assert!(lauteste(&ml) <= 80, "leise Kick bleibt zurück: {}", lauteste(&ml));

        // Offene Hats und Becken fehlen leise und sind laut da.
        for rolle in [Rolle::HatOffen, Rolle::Becken] {
            assert!(ml.zeile(rolle).unwrap().ist_leer(), "{}: {rolle} bei leise", beschreibe(&e));
            assert!(!mh.zeile(rolle).unwrap().ist_leer(), "{}: kein {rolle} bei laut", beschreibe(&e));
        }
        // Laut spielen mehr Rollen mit als leise.
        let belegt = |m: &DrumMuster| m.zeilen.iter().filter(|z| !z.ist_leer()).count();
        assert!(belegt(&mh) >= belegt(&ml) + 2, "{}", beschreibe(&e));
    }
}

#[test]
fn offene_und_geschlossene_hat_nie_auf_demselben_step() {
    for e in grundlagen() {
        for (laut, komplex) in [(0.5, 0.5), (1.0, 1.0), (0.7, 0.2)] {
            let mut e = e.clone();
            e.laut = laut;
            e.komplex = komplex;
            let m = muster(&e, 8);
            let offen = m.zeile(Rolle::HatOffen).unwrap();
            assert!(!offen.ist_leer() || laut < 0.6, "{}: keine offene Hat", beschreibe(&e));
            for (i, _) in offen.schlaege() {
                assert!(!m.an(Rolle::HatZu, i), "{}: Step {i} offen und zu", beschreibe(&e));
            }
        }
    }
}

#[test]
fn becken_steht_nur_am_anfang_grosser_abschnitte() {
    for e in grundlagen() {
        let mut e = e.clone();
        e.laut = 1.0;
        let m = muster(&e, 16);
        let becken: Vec<usize> = m.zeile(Rolle::Becken).unwrap().schlaege().map(|(i, _)| i).collect();
        assert_eq!(
            becken,
            [0, 4 * m.steps_je_takt, 8 * m.steps_je_takt, 12 * m.steps_je_takt],
            "{}",
            beschreibe(&e)
        );
        e.laut = 0.7;
        let m = muster(&e, 16);
        let becken: Vec<usize> = m.zeile(Rolle::Becken).unwrap().schlaege().map(|(i, _)| i).collect();
        assert_eq!(becken, [0], "bei 0,7 nur am Anfang");
    }
}

// ---------------------------------------------------------------------------
// Stetigkeit
// ---------------------------------------------------------------------------

#[test]
fn kleine_aenderungen_am_feld_aendern_wenig() {
    // In Schritten von 0,02 über das ganze Feld: von Schritt zu Schritt ändert sich
    // nur ein kleiner Teil des Musters, über den ganzen Weg aber viel.
    for e in grundlagen() {
        for achse in ["komplex", "laut"] {
            let setze = |wert: f32| {
                let mut e = e.clone();
                match achse {
                    "komplex" => e.komplex = wert,
                    _ => e.laut = wert,
                }
                e
            };
            let mut vorher = muster(&setze(0.0), 8);
            let mut groesster_sprung = 0;
            let mut weg = 0;
            for schritt in 1..=50 {
                let m = muster(&setze(schritt as f32 / 50.0), 8);
                let d = unterschiede(&vorher, &m);
                // Höchstens ein Sechstel der Schläge auf einmal (gemessen: im Mittel
                // 2,4 Steps je Schritt, im schlimmsten Fall 22 von 160).
                let erlaubt = (m.anzahl() / 6).max(12);
                assert!(
                    d <= erlaubt,
                    "{} · {achse} {:.2}: {d} Steps auf einmal geändert (von {})",
                    beschreibe(&e),
                    schritt as f32 / 50.0,
                    m.anzahl()
                );
                // Der Anschlag ändert sich nur in kleinen Stufen.
                for z in &m.zeilen {
                    for (i, anschlag) in z.schlaege() {
                        let alt = vorher.step(z.rolle, i);
                        if alt.an && achse == "laut" {
                            assert!(
                                anschlag.abs_diff(alt.anschlag) <= 3,
                                "{} · {achse}: Anschlag springt {} → {anschlag}",
                                beschreibe(&e),
                                alt.anschlag
                            );
                        }
                    }
                }
                groesster_sprung = groesster_sprung.max(d);
                weg += d;
                vorher = m;
            }
            // Über den ganzen Weg ändert sich viel, verteilt auf viele Schritte.
            if achse == "komplex" {
                assert!(weg >= 40, "{}: komplex ändert nur {weg} Steps", beschreibe(&e));
            }
            assert!(
                weg < 60 || weg >= 4 * groesster_sprung,
                "{} · {achse}: zu viel ändert sich an einer Stelle (Weg {weg}, größter Sprung {groesster_sprung})",
                beschreibe(&e)
            );
        }
    }
}

#[test]
fn kleine_aenderungen_an_den_reglern_aendern_wenig() {
    for e in grundlagen() {
        for gruppe in Gruppe::ALLE {
            let mut vorher: Option<DrumMuster> = None;
            for schritt in 0..=50 {
                let mut e = e.clone();
                e.gruppe_mut(gruppe).menge = schritt as f32 / 50.0;
                let m = muster(&e, 8);
                if let Some(alt) = &vorher {
                    let d = unterschiede(alt, &m);
                    assert!(
                        d <= (m.anzahl() / 6).max(12),
                        "{} · Menge {}: {d} Steps auf einmal",
                        beschreibe(&e),
                        gruppe.name()
                    );
                    // Mehr Menge nimmt nichts weg, und nur die eigene Gruppe ändert sich.
                    assert!(schlaege(alt).is_subset(&schlaege(&m)));
                    for z in &m.zeilen {
                        if z.rolle.gruppe() != gruppe {
                            assert_eq!(
                                Some(z),
                                alt.zeile(z.rolle),
                                "{}: Regler {} ändert {}",
                                beschreibe(&e),
                                gruppe.name(),
                                z.rolle
                            );
                        }
                    }
                }
                vorher = Some(m);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Gruppen
// ---------------------------------------------------------------------------

#[test]
fn ausgeschaltete_gruppen_fehlen() {
    for e in grundlagen() {
        let voll = muster(&e, 8);
        for gruppe in Gruppe::ALLE {
            let mut e = e.clone();
            e.gruppe_mut(gruppe).an = false;
            let m = muster(&e, 8);
            for z in &m.zeilen {
                assert_ne!(z.rolle.gruppe(), gruppe, "{}: {} trotz aus", beschreibe(&e), z.rolle);
            }
            // Die übrigen Zeilen sind noch alle da.
            let erwartet: Vec<Rolle> = voll
                .zeilen
                .iter()
                .map(|z| z.rolle)
                .filter(|r| r.gruppe() != gruppe)
                .collect();
            let da: Vec<Rolle> = m.zeilen.iter().map(|z| z.rolle).collect();
            assert_eq!(da, erwartet);
        }
    }
}

#[test]
fn ausschalten_einer_gruppe_laesst_die_anderen_in_ruhe() {
    for e in grundlagen() {
        let mut e = e.clone();
        e.fills.haeufigkeit = 0.0; // Fills wählen ihre Figur nach den Gruppen, die an sind.
        let voll = muster(&e, 8);
        for gruppe in [Gruppe::Kick, Gruppe::SnareClap, Gruppe::Percussion] {
            let mut e = e.clone();
            e.gruppe_mut(gruppe).an = false;
            let m = muster(&e, 8);
            for z in &m.zeilen {
                assert_eq!(Some(z), voll.zeile(z.rolle), "{}: {}", beschreibe(&e), z.rolle);
            }
        }
    }
}

#[test]
fn alle_gruppen_aus_ergibt_ein_leeres_muster() {
    let mut e = DrummerEinstellungen::fuer_stil(Stil::Techno);
    for gruppe in Gruppe::ALLE {
        e.gruppe_mut(gruppe).an = false;
    }
    e.fills.haeufigkeit = 1.0;
    let m = muster(&e, 8);
    assert!(m.zeilen.is_empty());
    assert_eq!(m.anzahl(), 0);
    assert_eq!(m.steps_gesamt(), 128);
}

#[test]
fn nur_eine_gruppe_an() {
    for stil in Stil::ALLE {
        for gruppe in Gruppe::ALLE {
            let mut e = DrummerEinstellungen::fuer_stil(stil);
            e.laut = 0.8;
            e.komplex = 0.8;
            e.fills.haeufigkeit = 1.0;
            for g in Gruppe::ALLE {
                e.gruppe_mut(g).an = g == gruppe;
            }
            let m = muster(&e, 8);
            assert!(m.anzahl() > 0, "{} nur {}", stil.name(), gruppe.name());
            assert!(m.zeilen.iter().all(|z| z.rolle.gruppe() == gruppe));
        }
    }
}

// ---------------------------------------------------------------------------
// Fills
// ---------------------------------------------------------------------------

/// Takte (ab 0), in denen sich zwei Muster unterscheiden.
fn geaenderte_takte(a: &DrumMuster, b: &DrumMuster) -> BTreeSet<usize> {
    let mut takte = BTreeSet::new();
    for z in &a.zeilen {
        let andere = b.zeile(z.rolle).unwrap();
        for (i, (x, y)) in z.steps.iter().zip(&andere.steps).enumerate() {
            if x != y {
                takte.insert(i / a.steps_je_takt);
            }
        }
    }
    takte
}

#[test]
fn fills_stehen_nur_an_phrasenenden() {
    for e in grundlagen() {
        for (phrase, erwartet) in [(Phrase::Vier, vec![3, 7, 11, 15]), (Phrase::Acht, vec![7, 15])] {
            let mut ohne = e.clone();
            ohne.fills.phrase = phrase;
            ohne.fills.haeufigkeit = 0.0;
            let mut mit = ohne.clone();
            mit.fills.haeufigkeit = 1.0;
            mit.fills.groesse = 0.6;
            let (a, b) = (muster(&ohne, 16), muster(&mit, 16));
            let geaendert: Vec<usize> = geaenderte_takte(&a, &b).into_iter().collect();
            assert_eq!(
                geaendert, erwartet,
                "{} · Phrase {phrase:?}: Fills in den Takten {geaendert:?} (ab 0 gezählt)",
                beschreibe(&e)
            );
        }
    }
}

#[test]
fn ohne_fills_bleibt_das_muster_unberuehrt_und_kurze_muster_haben_keins() {
    for e in grundlagen() {
        // Drei Takte sind kürzer als jede Phrase: kein Fill, egal wie der Regler steht.
        let mut ohne = e.clone();
        ohne.fills.haeufigkeit = 0.0;
        assert_eq!(muster(&e, 3), muster(&ohne, 3), "{}", beschreibe(&e));
    }
}

#[test]
fn fill_groesse_reicht_von_halber_zaehlzeit_bis_ganzem_takt() {
    for e in grundlagen() {
        let mut ohne = e.clone();
        ohne.fills.haeufigkeit = 0.0;
        let basis = muster(&ohne, 4);
        let je_takt = basis.steps_je_takt;
        let fruehester = |groesse: f32| {
            let mut mit = e.clone();
            mit.fills.haeufigkeit = 1.0;
            mit.fills.groesse = groesse;
            let m = muster(&mit, 4);
            let mut erster = None;
            for z in &m.zeilen {
                let alt = basis.zeile(z.rolle).unwrap();
                for (i, (x, y)) in z.steps.iter().zip(&alt.steps).enumerate() {
                    if x != y {
                        assert_eq!(i / je_takt, 3, "Änderung außerhalb des letzten Takts");
                        erster = Some(erster.map_or(i % je_takt, |e: usize| e.min(i % je_takt)));
                    }
                }
            }
            erster.expect("mit Häufigkeit 1 gibt es ein Fill")
        };
        // Klein: nur die letzte halbe Zählzeit.
        let klein = fruehester(0.0);
        assert!(
            klein >= je_takt - je_takt / 8,
            "{}: kleines Fill beginnt bei Step {klein} von {je_takt}",
            beschreibe(&e)
        );
        // Groß: darf den ganzen Takt nutzen und beginnt spätestens in der Taktmitte.
        let gross = fruehester(1.0);
        assert!(
            gross <= je_takt / 2,
            "{}: großes Fill beginnt erst bei Step {gross} von {je_takt}",
            beschreibe(&e)
        );
        // Dazwischen wächst es.
        let mut vorher = je_takt;
        for schritt in 0..=10 {
            let anfang = fruehester(schritt as f32 / 10.0);
            assert!(anfang <= vorher + je_takt / 4, "{}: Fill schrumpft stark", beschreibe(&e));
            vorher = vorher.min(anfang);
        }
    }
}

#[test]
fn fill_haeufigkeit_holt_zuerst_die_grossen_abschnitte() {
    for e in grundlagen() {
        let mut ohne = e.clone();
        ohne.fills.haeufigkeit = 0.0;
        let basis = muster(&ohne, 32);
        let fill_takte = |haeufigkeit: f32| {
            let mut mit = e.clone();
            mit.fills.haeufigkeit = haeufigkeit;
            geaenderte_takte(&basis, &muster(&mit, 32))
        };
        // Selten: nur am Ende von 16 Takten.
        let selten = fill_takte(0.22);
        assert_eq!(selten.into_iter().collect::<Vec<_>>(), [15, 31], "{}", beschreibe(&e));
        // Mittel: auch am Ende von 8 Takten, noch nicht nach jedem vierten.
        let mittel = fill_takte(0.45);
        assert_eq!(mittel.into_iter().collect::<Vec<_>>(), [7, 15, 23, 31], "{}", beschreibe(&e));
        // Immer: an jedem Phrasenende.
        let immer = fill_takte(1.0);
        assert_eq!(
            immer.into_iter().collect::<Vec<_>>(),
            [3, 7, 11, 15, 19, 23, 27, 31],
            "{}",
            beschreibe(&e)
        );
        // Mehr Häufigkeit nimmt kein Fill weg.
        let mut vorher = BTreeSet::new();
        for schritt in 0..=20 {
            let takte = fill_takte(schritt as f32 / 20.0);
            assert!(vorher.is_subset(&takte), "{}", beschreibe(&e));
            vorher = takte;
        }
    }
}

#[test]
fn ein_drehregler_fuer_fills() {
    use osynth_drummer::Fills;
    let vorgabe = Fills::default();
    // Die Vorgabe ist die Mitte des Reglers.
    assert_eq!(vorgabe.mit_regler(0.5), vorgabe);
    assert_eq!(vorgabe.regler(), 0.5);
    let aus = vorgabe.mit_regler(0.0);
    assert_eq!(aus.haeufigkeit, 0.0);
    let mut vorher = aus;
    for schritt in 1..=20 {
        let f = vorgabe.mit_regler(schritt as f32 / 20.0);
        assert!(f.haeufigkeit > vorher.haeufigkeit && f.groesse > vorher.groesse);
        assert!((0.0..=1.0).contains(&f.groesse));
        assert_eq!(f.regler(), schritt as f32 / 20.0);
        vorher = f;
    }
    let acht = Fills { phrase: Phrase::Acht, ..vorgabe };
    assert_eq!(acht.mit_regler(0.9).phrase, Phrase::Acht);
    assert_eq!(vorgabe.mit_regler(f32::NAN).haeufigkeit, 0.0);

    // Regler auf 0: kein Fill. Regler voll: Fill an jedem Phrasenende.
    for stil in Stil::ALLE {
        let mut e = DrummerEinstellungen::fuer_stil(stil);
        e.fills = e.fills.mit_regler(0.0);
        let ohne = muster(&e, 8);
        e.fills = e.fills.mit_regler(1.0);
        let mit = muster(&e, 8);
        let takte: Vec<usize> = geaenderte_takte(&ohne, &mit).into_iter().collect();
        assert_eq!(takte, [3, 7], "{}", stil.name());
    }
}

#[test]
fn fill_spielt_auf_snare_toms_oder_clap_und_fuehrt_zum_taktende() {
    for e in grundlagen() {
        let mut e = e.clone();
        e.fills.groesse = 0.8;
        e.laut = 0.7;
        let m = muster(&e, 4);
        let je_takt = m.steps_je_takt;
        let letzte_zaehlzeit = 4 * je_takt - je_takt / 4..4 * je_takt;
        let im_fill: usize = m
            .zeilen
            .iter()
            .filter(|z| z.rolle != Rolle::Kick && z.rolle.gruppe() != Gruppe::Hats)
            .map(|z| z.schlaege().filter(|(i, _)| letzte_zaehlzeit.contains(i)).count())
            .sum();
        let trap_hat_wirbel = m
            .zeile(Rolle::HatZu)
            .unwrap()
            .schlaege()
            .filter(|(i, _)| letzte_zaehlzeit.contains(i))
            .count();
        assert!(
            im_fill >= 2 || trap_hat_wirbel >= 4,
            "{}: Fill mit {im_fill} Schlägen auf der letzten Zählzeit\n{}",
            beschreibe(&e),
            m.als_text()
        );
    }
}

#[test]
fn fill_kommt_auch_ohne_percussion_und_ohne_snare() {
    for stil in Stil::ALLE {
        let mut e = DrummerEinstellungen::fuer_stil(stil);
        e.fills.haeufigkeit = 1.0;
        e.fills.groesse = 0.7;
        let mut ohne_fill = e.clone();
        ohne_fill.fills.haeufigkeit = 0.0;
        for aus in [Gruppe::Percussion, Gruppe::SnareClap] {
            for saat in 1..=8 {
                let mut e = e.clone();
                e.saat = saat;
                e.gruppe_mut(aus).an = false;
                let mut ohne = ohne_fill.clone();
                ohne.saat = saat;
                ohne.gruppe_mut(aus).an = false;
                assert_ne!(
                    muster(&e, 4),
                    muster(&ohne, 4),
                    "{} ohne {}: kein Fill (Saat {saat})",
                    stil.name(),
                    aus.name()
                );
            }
        }
    }
}
