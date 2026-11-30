//! Die Stile: Die Daten sind sauber geschrieben, und jedes Muster trägt die
//! Merkmale, an denen ein Produzent den Stil erkennt.

use osynth_drummer::stile::SpurArt;
use osynth_drummer::{
    DrumMuster, DrummerEinstellungen, Rolle, Schrittweite, Stil, Taktart, erzeuge,
};

/// Alle Grundmuster eines Stils über ein Gitter von Feldpunkten und Saaten, ohne Fills.
fn alle_muster(stil: Stil, takte: u32) -> Vec<(DrummerEinstellungen, DrumMuster)> {
    let mut alle = Vec::new();
    for gm in 0..stil.grundmuster_namen().len() {
        for saat in 1..=6 {
            for laut in [0.0, 0.3, 0.6, 1.0] {
                for komplex in [0.0, 0.3, 0.6, 1.0] {
                    let mut e = DrummerEinstellungen::fuer_stil(stil);
                    e.grundmuster = Some(gm as u8);
                    e.saat = saat;
                    e.laut = laut;
                    e.komplex = komplex;
                    e.fills.haeufigkeit = 0.0;
                    let m = erzeuge(&e, takte, Taktart::VIER_VIERTEL).unwrap();
                    alle.push((e, m));
                }
            }
        }
    }
    alle
}

/// Schlägt die Rolle in jedem Takt auf allen genannten Sechzehnteln?
fn in_jedem_takt(m: &DrumMuster, rollen: &[Rolle], sechzehntel: &[usize]) -> bool {
    let je_16 = m.steps_je_takt / 16;
    (0..m.takte as usize).all(|takt| {
        sechzehntel.iter().all(|s| {
            let index = takt * m.steps_je_takt + s * je_16;
            rollen.iter().any(|r| m.an(*r, index))
        })
    })
}

/// Schlägt die Rolle irgendwo auf einem der genannten Sechzehntel?
fn irgendwo(m: &DrumMuster, rolle: Rolle, sechzehntel: &[usize]) -> bool {
    let je_16 = m.steps_je_takt / 16;
    (0..m.takte as usize).any(|takt| {
        sechzehntel
            .iter()
            .any(|s| m.an(rolle, takt * m.steps_je_takt + s * je_16))
    })
}

fn kontext(e: &DrummerEinstellungen, m: &DrumMuster) -> String {
    format!(
        "{} · Grundmuster {:?} · Saat {} · laut {} · komplex {}\n{}",
        e.stil.name(),
        e.grundmuster,
        e.saat,
        e.laut,
        e.komplex,
        m.als_text()
    )
}

const ZAEHLZEITEN: [usize; 4] = [0, 4, 8, 12];
const OFFBEATS: [usize; 4] = [2, 6, 10, 14];
const ZWEI_UND_VIER: [usize; 2] = [4, 12];
const ZWISCHEN_DEN_VIERTELN: [usize; 12] = [1, 2, 3, 5, 6, 7, 9, 10, 11, 13, 14, 15];

#[test]
fn daten_sind_sauber_geschrieben() {
    for stil in Stil::ALLE {
        let d = stil.daten();
        assert_eq!(d.stil, stil);
        assert!(d.grundmuster.len() >= 3, "{}: mehrere Grundmuster", d.name);
        assert!(d.fills.len() >= 2, "{}: mehrere Fills", d.name);
        assert!(d.tempo.von <= d.tempo.typisch && d.tempo.typisch <= d.tempo.bis);
        assert!((0.0..=1.0).contains(&d.swing));
        let je_takt = d.schrittweite.steps_je_viertel() as usize * 4;

        let mut namen: Vec<&str> = d.grundmuster.iter().map(|g| g.name).collect();
        namen.sort();
        namen.dedup();
        assert_eq!(namen.len(), d.grundmuster.len(), "{}: Namen doppelt", d.name);

        for g in d.grundmuster {
            let wo = format!("{} · {}", d.name, g.name);
            for s in g.spuren {
                let takte: Vec<String> = s
                    .stufen
                    .split('|')
                    .map(|t| t.chars().filter(|c| !c.is_whitespace()).collect())
                    .collect();
                assert!(matches!(takte.len(), 1 | 2), "{wo}: {} Takte", takte.len());
                for t in &takte {
                    assert!(
                        t.len() == 16 || (t.len() == 32 && je_takt == 32),
                        "{wo} {:?}: Takt mit {} Zeichen: {t}",
                        s.rolle,
                        t.len()
                    );
                    assert!(
                        t.chars().all(|c| c == '.' || c.is_ascii_digit()),
                        "{wo} {:?}: unerlaubtes Zeichen in {t}",
                        s.rolle
                    );
                }
                assert!((0.0..1.0).contains(&s.ab_laut), "{wo}: ab_laut");
                if !s.betont.is_empty() {
                    let betont: Vec<String> = s
                        .betont
                        .split('|')
                        .map(|t| t.chars().filter(|c| !c.is_whitespace()).collect())
                        .collect();
                    assert_eq!(betont.len(), takte.len(), "{wo} {:?}: Takte in betont", s.rolle);
                    for (b, t) in betont.iter().zip(&takte) {
                        assert_eq!(b.len(), t.len(), "{wo} {:?}: Länge von betont", s.rolle);
                        for (cb, ct) in b.chars().zip(t.chars()) {
                            assert_eq!(
                                cb.is_ascii_digit(),
                                ct.is_ascii_digit(),
                                "{wo} {:?}: betont passt nicht zu den Stufen ({b} / {t})",
                                s.rolle
                            );
                        }
                    }
                }
                if s.art == SpurArt::Roll {
                    assert_eq!(je_takt, 32, "{wo}: Rolls nur auf dem 1/32-Raster");
                }
            }
            // Jedes Grundmuster hat ein Gerüst aus Kick und Snare oder Clap.
            for rolle in [Rolle::Kick] {
                assert!(
                    g.spuren.iter().any(|s| s.rolle == rolle && s.stufen.contains('0')),
                    "{wo}: kein Gerüst für {rolle}"
                );
            }
            assert!(
                g.spuren
                    .iter()
                    .any(|s| matches!(s.rolle, Rolle::Snare | Rolle::Clap)),
                "{wo}: weder Snare noch Clap"
            );
        }

        for f in d.fills {
            for s in f.spuren {
                let t: String = s.schlaege.chars().filter(|c| !c.is_whitespace()).collect();
                assert!(
                    t.len() == 16 || (t.len() == 32 && je_takt == 32),
                    "{} · Fill {}: {} Zeichen",
                    d.name,
                    f.name,
                    t.len()
                );
                assert!(
                    t.chars().all(|c| c == '.' || ('1'..='9').contains(&c)),
                    "{} · Fill {}: unerlaubtes Zeichen in {t}",
                    d.name,
                    f.name
                );
                // Ein Fill führt zum Taktende hin.
                assert!(
                    t[t.len() * 3 / 4..].chars().any(|c| c.is_ascii_digit()) || f.spuren.len() > 1,
                    "{} · Fill {}: nichts auf der letzten Zählzeit",
                    d.name,
                    f.name
                );
            }
        }
    }
}

#[test]
fn stufen_haeufen_sich_nicht() {
    // Liegen in einem Grundmuster viele Schläge auf derselben Stufe, kämen sie am
    // Feld fast gleichzeitig. Je Stufe darum höchstens 8 Schläge je Takt (eine
    // durchlaufende Achtel-Figur), über alle Spuren zusammen.
    for stil in Stil::ALLE {
        for g in stil.daten().grundmuster {
            let mut je_stufe = [0.0f32; 10];
            for s in g.spuren.iter().filter(|s| s.art == SpurArt::Haupt) {
                let takte: Vec<&str> = s.stufen.split('|').collect();
                for t in &takte {
                    for c in t.chars().filter_map(|c| c.to_digit(10)) {
                        je_stufe[c as usize] += 1.0 / takte.len() as f32;
                    }
                }
            }
            for (stufe, anzahl) in je_stufe.iter().enumerate().skip(1) {
                assert!(
                    *anzahl <= 8.0,
                    "{} · {}: {anzahl} Schläge je Takt auf Stufe {stufe}",
                    stil.name(),
                    g.name
                );
            }
            // Das Feld soll überall etwas bewirken: Schläge in der unteren und der
            // oberen Hälfte der Stufen.
            assert!(je_stufe[1..=4].iter().sum::<f32>() >= 2.0, "{} · {}", stil.name(), g.name);
            assert!(je_stufe[5..=9].iter().sum::<f32>() >= 2.0, "{} · {}", stil.name(), g.name);
        }
    }
}

#[test]
fn acht_stile_mit_namen_tempo_und_kit() {
    assert_eq!(Stil::ALLE.len(), 8);
    let mut namen: Vec<&str> = Stil::ALLE.iter().map(|s| s.name()).collect();
    namen.sort();
    namen.dedup();
    assert_eq!(namen.len(), 8);
    for stil in Stil::ALLE {
        assert!(!stil.beschreibung().is_empty());
        assert!(stil.tempo().enthaelt(stil.tempo().typisch));
        let _ = stil.kit();
    }
    assert!(Stil::House.tempo().enthaelt(124.0));
    assert!(Stil::TechHouse.tempo().enthaelt(126.0));
    assert!(Stil::Techno.tempo().enthaelt(135.0));
    assert!(Stil::Trap.tempo().enthaelt(140.0));
    assert!(Stil::DrumAndBass.tempo().enthaelt(174.0));
    assert!(Stil::UkGarage.tempo().enthaelt(132.0));
    assert!(Stil::HipHop.tempo().enthaelt(90.0));
    assert!(Stil::Electro.tempo().enthaelt(128.0));
    assert!(!Stil::House.tempo().enthaelt(174.0));
}

#[test]
fn zeilen_sind_die_rollen_des_stils() {
    for stil in Stil::ALLE {
        let e = DrummerEinstellungen::fuer_stil(stil);
        let m = erzeuge(&e, 4, Taktart::VIER_VIERTEL).unwrap();
        let rollen: Vec<Rolle> = m.zeilen.iter().map(|z| z.rolle).collect();
        assert_eq!(rollen, stil.daten().rollen(), "{}", stil.name());
        // Reihenfolge wie Rolle::ALLE, Kick zuerst.
        assert_eq!(rollen[0], Rolle::Kick);
        assert!(rollen.windows(2).all(|w| w[0] < w[1]));
        for pflicht in [Rolle::Kick, Rolle::Clap, Rolle::HatZu, Rolle::HatOffen, Rolle::Becken] {
            assert!(rollen.contains(&pflicht), "{}: {pflicht} fehlt", stil.name());
        }
    }
}

#[test]
fn house_kick_auf_jeder_zaehlzeit_clap_auf_2_und_4_hats_im_off() {
    assert_eq!(Stil::House.schrittweite(), Schrittweite::Sechzehntel);
    for (e, m) in alle_muster(Stil::House, 4) {
        let k = kontext(&e, &m);
        assert!(in_jedem_takt(&m, &[Rolle::Kick], &ZAEHLZEITEN), "Kick\n{k}");
        assert!(in_jedem_takt(&m, &[Rolle::Clap], &ZWEI_UND_VIER), "Clap\n{k}");
        assert!(
            in_jedem_takt(&m, &[Rolle::HatZu, Rolle::HatOffen], &OFFBEATS),
            "Hats im Off\n{k}"
        );
        // Der Clap liegt nur auf 2 und 4 (ein Auftakt direkt davor ist erlaubt).
        assert!(!irgendwo(&m, Rolle::Clap, &[0, 2, 6, 8, 10]), "Clap daneben\n{k}");
    }
}

#[test]
fn tech_house_gerade_kick_clap_und_offbeat() {
    for (e, m) in alle_muster(Stil::TechHouse, 4) {
        let k = kontext(&e, &m);
        assert!(in_jedem_takt(&m, &[Rolle::Kick], &ZAEHLZEITEN), "Kick\n{k}");
        assert!(in_jedem_takt(&m, &[Rolle::Clap], &ZWEI_UND_VIER), "Clap\n{k}");
        assert!(
            in_jedem_takt(&m, &[Rolle::HatZu, Rolle::HatOffen], &OFFBEATS),
            "Hats im Off\n{k}"
        );
        // Typisch sind Rim und Toms, sobald es komplexer wird.
        if e.komplex >= 0.6 {
            assert!(
                m.zeile(Rolle::Rim).unwrap().anzahl() + m.zeile(Rolle::TomTief).unwrap().anzahl()
                    >= 4,
                "Rim und Toms\n{k}"
            );
        }
    }
    assert!(Stil::TechHouse.swing() > 0.1);
}

#[test]
fn techno_gerade_kick_offbeat_hats_kein_swing() {
    assert_eq!(Stil::Techno.swing(), 0.0);
    for (e, m) in alle_muster(Stil::Techno, 4) {
        let k = kontext(&e, &m);
        assert!(in_jedem_takt(&m, &[Rolle::Kick], &ZAEHLZEITEN), "Kick\n{k}");
        assert!(
            in_jedem_takt(&m, &[Rolle::HatZu, Rolle::HatOffen], &OFFBEATS),
            "Hats im Off\n{k}"
        );
        // Snare und Clap bleiben auf 2 und 4 (Ghost-Notes sind leise).
        for rolle in [Rolle::Snare, Rolle::Clap] {
            let z = m.zeile(rolle).unwrap();
            for (i, anschlag) in z.schlaege() {
                let s = i % 16;
                assert!(
                    ZWEI_UND_VIER.contains(&s) || anschlag < 60,
                    "{rolle} laut auf Sechzehntel {s}\n{k}"
                );
            }
        }
        // Ride kommt nur, wenn es laut ist.
        if e.laut <= 0.3 {
            assert!(m.zeile(Rolle::Ride).unwrap().ist_leer(), "Ride bei leise\n{k}");
        }
        if e.laut >= 1.0 {
            assert!(!m.zeile(Rolle::Ride).unwrap().ist_leer(), "kein Ride bei laut\n{k}");
        }
    }
}

#[test]
fn trap_halftime_snare_auf_3_und_hat_rolls() {
    assert_eq!(Stil::Trap.schrittweite(), Schrittweite::Zweiunddreissigstel);
    for (e, m) in alle_muster(Stil::Trap, 4) {
        let k = kontext(&e, &m);
        assert_eq!(m.steps_je_takt, 32);
        // Halftime: Clap auf der 3, nichts Lautes von Snare und Clap auf 2 und 4.
        assert!(in_jedem_takt(&m, &[Rolle::Clap], &[8]), "Clap auf 3\n{k}");
        for rolle in [Rolle::Snare, Rolle::Clap] {
            assert!(!irgendwo(&m, rolle, &ZWEI_UND_VIER), "{rolle} auf 2 oder 4\n{k}");
        }
        assert!(in_jedem_takt(&m, &[Rolle::Kick], &[0]), "Kick auf 1\n{k}");
        // Die Kick ist versetzt, nicht gerade.
        assert!(!in_jedem_takt(&m, &[Rolle::Kick], &ZAEHLZEITEN), "gerade Kick\n{k}");
        assert!(irgendwo(&m, Rolle::Kick, &ZWISCHEN_DEN_VIERTELN), "Kick ohne Synkope\n{k}");
        // Hats in Achteln als Gerüst.
        assert!(
            in_jedem_takt(&m, &[Rolle::HatZu, Rolle::HatOffen], &[0, 2, 4, 6, 8, 10, 12, 14]),
            "Achtel-Hats\n{k}"
        );
        // Hat-Rolls: Läufe aus 32steln, sobald es komplex wird; einfach bleibt ohne.
        let hats = m.zeile(Rolle::HatZu).unwrap();
        let laengster_lauf = hats
            .steps
            .split(|s| !s.an)
            .map(|lauf| lauf.len())
            .max()
            .unwrap_or(0);
        let auf_32steln = hats.schlaege().filter(|(i, _)| i % 2 == 1).count();
        if e.komplex >= 1.0 {
            assert!(laengster_lauf >= 4, "kein Hat-Roll bei komplex 1\n{k}");
        }
        if e.komplex <= 0.0 {
            assert_eq!(auf_32steln, 0, "32stel bei einfach\n{k}");
        }
    }
}

#[test]
fn drum_and_bass_snare_auf_2_und_4_mit_synkopierter_kick() {
    assert_eq!(Stil::DrumAndBass.tempo().typisch, 174.0);
    for (e, m) in alle_muster(Stil::DrumAndBass, 4) {
        let k = kontext(&e, &m);
        assert!(in_jedem_takt(&m, &[Rolle::Snare], &ZWEI_UND_VIER), "Snare\n{k}");
        assert!(in_jedem_takt(&m, &[Rolle::Kick], &[0]), "Kick auf 1\n{k}");
        // Two-Step: die zweite Kick liegt auf der „3 und“, nicht auf der 3.
        assert!(in_jedem_takt(&m, &[Rolle::Kick], &[10]), "Kick auf 3 und\n{k}");
        assert!(!irgendwo(&m, Rolle::Kick, &[4, 8, 12]), "Kick auf 2, 3 oder 4\n{k}");
        assert!(
            in_jedem_takt(&m, &[Rolle::HatZu, Rolle::HatOffen], &[0, 2, 4, 6, 8, 10, 12, 14]),
            "Achtel-Hats\n{k}"
        );
    }
}

#[test]
fn uk_garage_versetzte_kick_und_geshuffelte_hats() {
    assert!(Stil::UkGarage.swing() >= 0.3, "UK Garage lebt vom Swing");
    for (e, m) in alle_muster(Stil::UkGarage, 4) {
        let k = kontext(&e, &m);
        assert_eq!(m.swing, Stil::UkGarage.swing());
        assert!(in_jedem_takt(&m, &[Rolle::Kick], &[0]), "Kick auf 1\n{k}");
        // 2-Step: keine Kick auf 2, 3 und 4, dafür versetzt dazwischen.
        assert!(!irgendwo(&m, Rolle::Kick, &[4, 8, 12]), "gerade Kick\n{k}");
        for takt in 0..m.takte as usize {
            let versetzt = ZWISCHEN_DEN_VIERTELN
                .iter()
                .any(|s| m.an(Rolle::Kick, takt * 16 + s));
            assert!(versetzt, "Takt {} ohne versetzte Kick\n{k}", takt + 1);
        }
        assert!(in_jedem_takt(&m, &[Rolle::Snare], &ZWEI_UND_VIER), "Snare\n{k}");
        assert!(
            in_jedem_takt(&m, &[Rolle::HatZu, Rolle::HatOffen], &OFFBEATS),
            "Hats im Off\n{k}"
        );
        // Geshuffelt: Sobald es etwas komplexer wird, liegen Hats auf der letzten
        // Sechzehntel der Zählzeit, also genau auf den Steps, die der Swing verschiebt.
        if e.komplex >= 0.6 {
            assert!(irgendwo(&m, Rolle::HatZu, &[3, 7, 11, 15]), "keine Shuffle-Hats\n{k}");
        }
    }
}

#[test]
fn hip_hop_boom_bap() {
    let tempo = Stil::HipHop.tempo();
    assert!((84.0..=98.0).contains(&tempo.typisch));
    assert!(Stil::HipHop.swing() >= 0.2);
    for (e, m) in alle_muster(Stil::HipHop, 4) {
        let k = kontext(&e, &m);
        assert!(in_jedem_takt(&m, &[Rolle::Snare], &ZWEI_UND_VIER), "Snare\n{k}");
        assert!(in_jedem_takt(&m, &[Rolle::Kick], &[0]), "Kick auf 1\n{k}");
        assert!(!irgendwo(&m, Rolle::Kick, &ZWEI_UND_VIER), "Kick auf 2 oder 4\n{k}");
        assert!(irgendwo(&m, Rolle::Kick, &ZWISCHEN_DEN_VIERTELN), "Kick ohne Synkope\n{k}");
        assert!(
            in_jedem_takt(&m, &[Rolle::HatZu, Rolle::HatOffen], &[0, 2, 4, 6, 8, 10, 12, 14]),
            "Achtel-Hats\n{k}"
        );
    }
}

#[test]
fn electro_gebrochene_kick_und_snare_auf_2_und_4() {
    for (e, m) in alle_muster(Stil::Electro, 4) {
        let k = kontext(&e, &m);
        assert!(in_jedem_takt(&m, &[Rolle::Snare], &ZWEI_UND_VIER), "Snare\n{k}");
        assert!(in_jedem_takt(&m, &[Rolle::Kick], &[0]), "Kick auf 1\n{k}");
        assert!(!irgendwo(&m, Rolle::Kick, &ZWEI_UND_VIER), "Kick auf 2 oder 4\n{k}");
        for takt in 0..m.takte as usize {
            let versetzt = ZWISCHEN_DEN_VIERTELN
                .iter()
                .any(|s| m.an(Rolle::Kick, takt * 16 + s));
            assert!(versetzt, "Takt {} ohne versetzte Kick\n{k}", takt + 1);
        }
        assert!(
            in_jedem_takt(&m, &[Rolle::HatZu, Rolle::HatOffen], &[0, 2, 4, 6, 8, 10, 12, 14]),
            "Achtel-Hats\n{k}"
        );
    }
}

#[test]
fn einfach_und_leise_ist_nur_das_geruest() {
    // Ganz links unten im Feld bleibt das, was den Stil ausmacht: wenige Rollen.
    for stil in Stil::ALLE {
        for gm in 0..stil.grundmuster_namen().len() {
            let mut e = DrummerEinstellungen::fuer_stil(stil);
            e.grundmuster = Some(gm as u8);
            e.laut = 0.0;
            e.komplex = 0.0;
            e.fills.haeufigkeit = 0.0;
            let m = erzeuge(&e, 2, Taktart::VIER_VIERTEL).unwrap();
            let belegt = m.zeilen.iter().filter(|z| !z.ist_leer()).count();
            assert!(
                (2..=4).contains(&belegt),
                "{} · {}: {belegt} Rollen im Gerüst\n{}",
                stil.name(),
                stil.grundmuster_namen()[gm],
                m.als_text()
            );
            for rolle in [Rolle::HatOffen, Rolle::Ride, Rolle::Becken] {
                assert!(m.zeile(rolle).is_none_or(|z| z.ist_leer()), "{rolle} bei leise");
            }
        }
    }
}
