//! Tests mit Blick in den Kern: Noten-Timing über Block- und Loop-Grenzen, Ausgangsschutz mit
//! absichtlich kaputten Daten (NaN, Inf, +700 dB), Einblendung.
use crate::clips::{ClipListe, Gerendert, RtAudioClip};
use crate::kern::{Frist, Kern, KernOptionen};
use crate::steuerung::{SteuerOptionen, Steuerung, paar};
use crate::{Befehl, Ereignis, Schutz};
use osynth_modell::*;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

fn quelle() -> impl crate::SampleQuelle {
    |_: &SampleVerweis| PathBuf::from("/nicht/da.wav")
}

fn aufbauen(p: &Projekt, einblenden: bool) -> (Steuerung, Kern) {
    let opt = SteuerOptionen {
        kern: KernOptionen { frist: Frist::Fest(1_000_000_000), eingaenge: 0, ausgang_db: 0.0, einblenden, klick: false, kopfhoerer: false, deckel_db: 0.0, schutz_grenze_db: crate::SCHUTZ_GRENZE_STANDARD_DB, auto_mithoeren: true },
        aufnahme_ordner: None,
        lautheit: false,
        aufnahme_korrektur: 0,
    };
    let (mut st, kern) = paar(48000, opt);
    st.projekt(p, &quelle());
    st.warten(Duration::from_secs(5)).unwrap();
    (st, kern)
}

fn midi_projekt() -> Projekt {
    let mut p = Projekt::neu("Noten", 120.0);
    p.loop_bereich = LoopBereich { an: true, start: 0.0, ende: 2.0 };
    let s = p.spur_hinzufuegen("Lead", SpurArt::Midi);
    let n = |t, s, l| Note { tonhoehe: t, start: s, laenge: l, anschlag: 100, kanal: 0, stumm: false };
    s.clip_hinzufuegen("Hook", 0.0, 4.0, ClipInhalt::Midi(MidiClip { noten: vec![n(60, 0.0, 0.5), n(62, 1.5, 1.0), n(64, 1.0, 0.25)], ..Default::default() }));
    p
}

/// Ereignisse der ersten Spur über `gesamt` Samples in Blöcken der Größe `block`.
fn noten_lauf(block: usize, gesamt: usize) -> Vec<(usize, u8, u8)> {
    let p = midi_projekt();
    let (mut st, mut kern) = aufbauen(&p, false);
    st.befehl(Befehl::Abspielen);
    st.pflegen();
    let mut l = vec![0f32; block];
    let mut r = vec![0f32; block];
    let mut aus = Vec::new();
    let mut s = 0;
    while s < gesamt {
        let m = block.min(gesamt - s);
        kern.prozess(m, &[], &[], &mut l[..m], &mut r[..m]);
        let g = kern.graph_mut().unwrap();
        for e in &g.kanaele[0].midi.ev {
            aus.push((s + e.offset as usize, e.status, e.d1));
        }
        s += m;
    }
    aus
}

#[test]
fn noten_ueber_loop_und_bloecke() {
    // 120 BPM, 48 kHz: 24000 Samples pro Schlag, Loop 0…2 Schläge = 48000 Samples
    let soll_runde = |a: usize| {
        vec![
            (a, 0x90, 60),
            (a + 12000, 0x80, 60),
            (a + 24000, 0x90, 64),
            (a + 30000, 0x80, 64),
            (a + 36000, 0x90, 62),
        ]
    };
    let mut soll = Vec::new();
    for runde in 0..3 {
        let a = runde * 48000;
        if runde > 0 {
            // Loop-Sprung: hängende Note 62 endet genau an der Loop-Grenze, dann neu von vorn
            soll.push((a, 0x80, 62));
        }
        soll.extend(soll_runde(a));
    }
    for block in [64, 100, 37, 4096, 3001] {
        let ist = noten_lauf(block, 3 * 48000);
        assert_eq!(ist, soll, "Blockgröße {block}");
    }
}

#[test]
fn stop_und_springen_beenden_noten() {
    let mut p = midi_projekt();
    p.loop_bereich.an = false;
    let (mut st, mut kern) = aufbauen(&p, false);
    let mut l = vec![0f32; 128];
    let mut r = vec![0f32; 128];
    let mut lauf = |kern: &mut Kern| -> Vec<(u32, u8, u8)> {
        kern.prozess(128, &[], &[], &mut l, &mut r);
        kern.graph_mut().unwrap().kanaele[0].midi.ev.iter().map(|e| (e.offset, e.status, e.d1)).collect()
    };
    st.befehl(Befehl::Abspielen);
    st.pflegen();
    assert_eq!(lauf(&mut kern), vec![(0, 0x90, 60)]);
    st.befehl(Befehl::Stop);
    st.pflegen();
    assert_eq!(lauf(&mut kern), vec![(0, 0x80, 60)]);
    assert!(lauf(&mut kern).is_empty());
    // mitten in Note 62 springen und weiter
    st.befehl(Befehl::Springen(1.6));
    st.befehl(Befehl::Abspielen);
    st.pflegen();
    assert!(lauf(&mut kern).is_empty());
    st.befehl(Befehl::Springen(1.5));
    st.pflegen();
    assert_eq!(lauf(&mut kern), vec![(0, 0x90, 62)]);
    st.befehl(Befehl::Springen(0.0));
    st.pflegen();
    // erst Note 62 aus, dann Note 60 an (gleicher Zeitpunkt, Aus vor An)
    assert_eq!(lauf(&mut kern), vec![(0, 0x80, 62), (0, 0x90, 60)]);
    // zweimal Stop: an den Anfang
    st.befehl(Befehl::Springen(3.0));
    st.befehl(Befehl::Stop);
    st.befehl(Befehl::Stop);
    st.pflegen();
    lauf(&mut kern);
    assert!((st.status().position - 0.0).abs() < 1e-9);
}

#[test]
fn vorhoeren() {
    let p = midi_projekt();
    let (mut st, mut kern) = aufbauen(&p, false);
    let id = p.spuren[0].id.clone();
    st.befehl(Befehl::NoteVorhoeren { spur_id: id.clone(), tonhoehe: 67, anschlag: 90, an: true });
    st.pflegen();
    let mut l = vec![0f32; 64];
    let mut r = vec![0f32; 64];
    kern.prozess(64, &[], &[], &mut l, &mut r);
    let ev: Vec<_> = kern.graph_mut().unwrap().kanaele[0].midi.ev.iter().map(|e| (e.status, e.d1, e.d2)).collect();
    assert_eq!(ev, vec![(0x90, 67, 90)]);
    st.befehl(Befehl::NoteVorhoeren { spur_id: id, tonhoehe: 67, anschlag: 0, an: false });
    st.pflegen();
    kern.prozess(64, &[], &[], &mut l, &mut r);
    let ev: Vec<_> = kern.graph_mut().unwrap().kanaele[0].midi.ev.iter().map(|e| (e.status, e.d1)).collect();
    assert_eq!(ev, vec![(0x80, 67)]);
}

fn audio_projekt() -> Projekt {
    let mut p = Projekt::neu("Schutz", 120.0);
    p.spur_hinzufuegen("Lead", SpurArt::Audio);
    let hall = p.bus_hinzufuegen("Hall").id.clone();
    p.spuren[0].kanal.sends.push(Send { id: neue_id("send"), ziel: hall, pegel_db: 0.0, vor_fader: false, aus: false });
    p.spur_hinzufuegen("Bass", SpurArt::Audio);
    p
}

/// Kaputte Daten direkt als Clip in Spur `kanal` legen (unter Umgehung des Dekodierens,
/// das NaN sonst schon beim Laden entfernt).
fn kaputt_einlegen(kern: &mut Kern, kanal: usize, wert_bei: (usize, f32)) {
    let n = 48000;
    let mut l = vec![0.25f32; n];
    let r = vec![0.25f32; n];
    l[wert_bei.0] = wert_bei.1;
    let g = kern.graph_mut().unwrap();
    g.kanaele[kanal].clips = Some(Box::new(ClipListe {
        audio: vec![RtAudioClip {
            start: 0.0,
            ende: 1000.0,
            daten: Some(Arc::new(Gerendert { l, r, mono: false, zeitfaktor: 1.0, warp: None, band: None })),
            versatz: 0,
            wiederholen: false,
            pegel: 1.0,
            ein: 0.0,
            aus: 0.0,
            ein_exp: 1.0,
            aus_exp: 1.0,
            kante: 0.0,
            schleife: 0.0,
            schleife_anker: 0.0,
            kopf: 0.0,
            fuss: 1000.0,
        }],
        noten: Vec::new(),
        ..Default::default()
    }));
}

fn schutz_fall(wert: f32, grund_soll: &str) {
    let p = audio_projekt();
    let (mut st, mut kern) = aufbauen(&p, false);
    let mut l = vec![0f32; 256];
    let mut r = vec![0f32; 256];
    kern.prozess(256, &[], &[], &mut l, &mut r); // Graph übernehmen
    kaputt_einlegen(&mut kern, 0, (1000, wert));
    // gesunde zweite Spur
    kaputt_einlegen(&mut kern, 1, (0, 0.25));
    st.befehl(Befehl::Abspielen);
    st.pflegen();
    // Block 0..256 und 256..512: sauber, 0,25 + 0,25 (Send auf Hall) + 0,25 (Bass)
    kern.prozess(256, &[], &[], &mut l, &mut r);
    kern.prozess(256, &[], &[], &mut l, &mut r);
    assert!((l[255] - 0.75).abs() < 1e-6, "{}", l[255]);
    // Block 768..1024 enthält den kaputten Wert bei 1000: ganzer Block still
    kern.prozess(256, &[], &[], &mut l, &mut r);
    kern.prozess(256, &[], &[], &mut l, &mut r);
    assert!(l.iter().chain(r.iter()).all(|&x| x == 0.0), "Block mit {wert} nicht still");
    assert!(kern.graph_mut().unwrap().kanaele[0].defekt, "Lead nicht stumm geschaltet");
    assert!(!kern.graph_mut().unwrap().kanaele[1].defekt);
    let ev = st.ereignisse();
    assert!(ev.contains(&Ereignis::SchutzAusgeloest { grund: grund_soll.into() }), "{ev:?}");
    assert_eq!(st.status().schutz, Schutz::Ausgeloest { grund: grund_soll.into() });
    // bleibt still
    for _ in 0..20 {
        kern.prozess(256, &[], &[], &mut l, &mut r);
        assert!(l.iter().chain(r.iter()).all(|&x| x == 0.0));
    }
    // Zurücksetzen: Lead ist wieder frei (Clip bei 1000 ist vorbei), Einblendung ohne Sprung
    st.befehl(Befehl::SchutzZuruecksetzen);
    st.pflegen();
    kern.prozess(256, &[], &[], &mut l, &mut r);
    assert_eq!(st.status().schutz, Schutz::Bereit);
    assert!(!kern.graph_mut().unwrap().kanaele[0].defekt);
    assert!((l[255] - 0.75).abs() < 1e-6, "nach Zurücksetzen {}", l[255]);
}

#[test]
fn schutz_nan() {
    schutz_fall(f32::NAN, "NaN auf Lead");
}

#[test]
fn schutz_inf() {
    schutz_fall(f32::INFINITY, "Inf auf Lead");
}

#[test]
fn schutz_700_db() {
    // +700 dB = 10^35
    schutz_fall(1e35, "Pegel +700,0 dBFS auf Lead");
}

#[test]
fn schutz_pegel_am_master() {
    let mut p = audio_projekt();
    p.master.lautstaerke_db = 24.0; // 0,75 · 15,85 ≈ 11,89 ≈ +21,5 dBFS (> +18 dBFS Standard)
    let (mut st, mut kern) = aufbauen(&p, false);
    let mut l = vec![0f32; 256];
    let mut r = vec![0f32; 256];
    kern.prozess(256, &[], &[], &mut l, &mut r);
    kaputt_einlegen(&mut kern, 0, (0, 0.25));
    kaputt_einlegen(&mut kern, 1, (0, 0.25));
    st.befehl(Befehl::Abspielen);
    st.pflegen();
    for _ in 0..4 {
        kern.prozess(256, &[], &[], &mut l, &mut r);
    }
    assert!(l.iter().all(|&x| x == 0.0));
    let ev = st.ereignisse();
    let grund = ev
        .iter()
        .find_map(|e| match e {
            Ereignis::SchutzAusgeloest { grund } => Some(grund.clone()),
            _ => None,
        })
        .expect("Schutz");
    assert!(grund.starts_with("Pegel +") && grund.ends_with("dBFS am Master"), "{grund}");
    // kein Kanal stumm geschaltet: die Kanäle sind gesund, nur der Master ist zu laut
    assert!(!kern.graph_mut().unwrap().kanaele[0].defekt);
}

#[test]
fn einblendung_beim_start() {
    let p = audio_projekt();
    let (mut st, mut kern) = aufbauen(&p, true);
    let mut l = vec![0f32; 4096];
    let mut r = vec![0f32; 4096];
    kern.prozess(1, &[], &[], &mut l[..1], &mut r[..1]);
    kaputt_einlegen(&mut kern, 0, (0, 0.25));
    st.befehl(Befehl::Abspielen);
    st.pflegen();
    kern.prozess(4096, &[], &[], &mut l, &mut r);
    // steigt gleichmäßig über 50 ms (2400 Samples) an, kein Sprung
    let mut max_schritt = 0f32;
    for i in 1..4096 {
        max_schritt = max_schritt.max((l[i] - l[i - 1]).abs());
    }
    assert!(l[0] < 0.01, "{}", l[0]);
    assert!(max_schritt < 0.002, "Sprung {max_schritt}");
    assert!((l[4095] - 0.5).abs() < 1e-6);
}

#[test]
fn graph_tausch_behaelt_noten_und_werte() {
    let mut p = midi_projekt();
    p.loop_bereich.an = false;
    let (mut st, mut kern) = aufbauen(&p, false);
    st.befehl(Befehl::Abspielen);
    st.pflegen();
    let mut l = vec![0f32; 128];
    let mut r = vec![0f32; 128];
    kern.prozess(128, &[], &[], &mut l, &mut r);
    assert_eq!(kern.graph_mut().unwrap().kanaele[0].midi.aktiv.len(), 1);
    // Aufbau ändern (neuer Bus) → neuer Graph; Note 60 klingt weiter und endet richtig
    p.bus_hinzufuegen("Neu");
    st.projekt(&p, &quelle());
    st.pflegen();
    let g0 = kern.graph_mut().unwrap().generation;
    kern.prozess(128, &[], &[], &mut l, &mut r);
    let g = kern.graph_mut().unwrap();
    assert!(g.generation > g0);
    assert_eq!(g.kanaele[0].midi.aktiv.len(), 1);
    let mut offs = 0;
    for _ in 0..200 {
        kern.prozess(128, &[], &[], &mut l, &mut r);
        offs += kern.graph_mut().unwrap().kanaele[0].midi.ev.iter().filter(|e| e.status == 0x80 && e.d1 == 60).count();
    }
    assert_eq!(offs, 1);
}

#[test]
fn live_midi_auf_ausgewaehlter_spur() {
    let mut p = Projekt::neu("Live", 120.0);
    let a = p.spur_hinzufuegen("A", SpurArt::Midi).id.clone();
    let b = p.spur_hinzufuegen("B", SpurArt::Midi).id.clone();
    p.spur_mut(&b).unwrap().aufnahme = true; // R auf B, ausgewählt ist A
    let (mut st, mut kern) = aufbauen(&p, false);
    let mut l = vec![0f32; 64];
    let mut r = vec![0f32; 64];
    let mut lauf = |kern: &mut Kern, midi: &[crate::MidiEin]| -> [Vec<(u8, u8)>; 2] {
        kern.prozess(64, &[], midi, &mut l, &mut r);
        let g = kern.graph_mut().unwrap();
        [0, 1].map(|i| g.kanaele[i].midi.ev.iter().map(|e| (e.status, e.d1)).collect())
    };
    let an = crate::MidiEin::neu(5, [0x90, 60, 100]);
    let aus = crate::MidiEin::neu(5, [0x80, 60, 0]);
    // nichts ausgewählt: keine Spur spielt (auch nicht die mit R)
    assert_eq!(lauf(&mut kern, &[an]), [vec![], vec![]]);
    lauf(&mut kern, &[aus]);
    st.befehl(Befehl::SpurAusgewaehlt { spur_id: Some(a.clone()) });
    st.pflegen();
    assert_eq!(lauf(&mut kern, &[an]), [vec![(0x90, 60)], vec![]]);
    // Wechsel auf B, während 60 gehalten wird: A bekommt Note-Off
    st.befehl(Befehl::SpurAusgewaehlt { spur_id: Some(b.clone()) });
    st.pflegen();
    assert_eq!(lauf(&mut kern, &[]), [vec![(0x80, 60)], vec![]]);
    assert_eq!(lauf(&mut kern, &[an]), [vec![], vec![(0x90, 60)]]);
    // Neuaufbau (Spur dazu) behält die Auswahl und die gehaltene Note
    p.spur_hinzufuegen("C", SpurArt::Midi);
    st.projekt(&p, &quelle());
    st.pflegen();
    assert_eq!(lauf(&mut kern, &[aus]), [vec![], vec![(0x80, 60)]]);
}

#[test]
fn kopfhoerer_modus() {
    let mut p = audio_projekt();
    p.spuren[0].kanal.sends.clear();
    let opt = SteuerOptionen {
        kern: KernOptionen {
            frist: Frist::Fest(1_000_000_000),
            eingaenge: 0,
            ausgang_db: 0.0,
            einblenden: false,
            klick: false,
            kopfhoerer: true,
            deckel_db: -12.0,
            schutz_grenze_db: crate::SCHUTZ_GRENZE_STANDARD_DB,
            auto_mithoeren: true,
        },
        aufnahme_ordner: None,
        lautheit: false,
        aufnahme_korrektur: 0,
    };
    let (mut st, mut kern) = paar(48000, opt);
    st.projekt(&p, &quelle());
    st.warten(Duration::from_secs(5)).unwrap();
    let mut l = vec![0f32; 4096];
    let mut r = vec![0f32; 4096];
    kern.prozess(1, &[], &[], &mut l[..1], &mut r[..1]);
    kaputt_einlegen(&mut kern, 0, (0, 0.25));
    kaputt_einlegen(&mut kern, 1, (0, 0.25));
    st.befehl(Befehl::Abspielen);
    st.pflegen();
    let s = st.status();
    assert!(s.kopfhoerer && s.kopfhoerer_deckel_db == -12.0 && s.schutz_grenze_db == 18.0);
    // 0,25 + 0,25 = 0,5 am Master, hinter dem Deckel −12 dB
    kern.prozess(4096, &[], &[], &mut l, &mut r);
    let deckel = osynth_modell::db_zu_faktor(-12.0) as f32;
    assert!((l[100] - 0.5 * deckel).abs() < 1e-6, "{}", l[100]);
    // Deckel ändern: weich in 50 ms, kein Sprung
    st.befehl(Befehl::KopfhoererModus { an: true, deckel_db: -6.0 });
    st.pflegen();
    kern.prozess(4096, &[], &[], &mut l, &mut r);
    let schritt = l.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0f32, f32::max);
    let wo = l.windows(2).position(|w| (w[1] - w[0]).abs() == schritt);
    // Rampe: 0,5 × (1/2400) je Sample
    assert!(schritt < 5e-4, "Sprung {schritt} bei {wo:?}: {:?}", &l[..4]);
    assert!((l[4095] - 0.5 * osynth_modell::db_zu_faktor(-6.0) as f32).abs() < 1e-6);
    // Master +13 dB: 0,5 → +7 dBFS im Mix. Unter dem neuen Standard +18 dBFS (Entscheidung 1.12.)
    // kein Grund zum Stummschalten; der Kopfhörer-Deckel hält den Ausgang leise.
    p.master.lautstaerke_db = 13.0;
    st.projekt(&p, &quelle());
    st.pflegen();
    kern.prozess(4096, &[], &[], &mut l, &mut r);
    assert_eq!(st.status().schutz, Schutz::Bereit);
    assert!((l[4095] - 0.5 * osynth_modell::db_zu_faktor(13.0 - 6.0) as f32).abs() < 1e-4, "{}", l[4095]);
    // Spur 0 +6 dB, Master +24 dB: 0,25·2 + 0,25 = 0,75 → · 15,85 ≈ 11,89 (+21,5 dBFS > +18 dBFS): stumm
    p.spuren[0].kanal.lautstaerke_db = 6.0;
    p.master.lautstaerke_db = 24.0;
    st.projekt(&p, &quelle());
    st.pflegen();
    kern.prozess(256, &[], &[], &mut l[..256], &mut r[..256]);
    kern.prozess(256, &[], &[], &mut l[..256], &mut r[..256]);
    assert!(l[..256].iter().all(|&x| x == 0.0));
    p.spuren[0].kanal.lautstaerke_db = 0.0;
    p.master.lautstaerke_db = 6.5;
    st.projekt(&p, &quelle());
    st.pflegen();
    // Fader-Rampe auf +6,5 dB abwarten (Ausgang ist noch stumm)
    kern.prozess(4096, &[], &[], &mut l, &mut r);
    let s = st.status();
    assert!(matches!(&s.schutz, Schutz::Ausgeloest { grund } if grund.ends_with("am Master")), "{:?}", s.schutz);
    assert_eq!(s.schutz_ausloesungen, 1);
    st.befehl(Befehl::KopfhoererModus { an: false, deckel_db: -12.0 });
    st.befehl(Befehl::SchutzZuruecksetzen);
    st.pflegen();
    kern.prozess(256, &[], &[], &mut l[..256], &mut r[..256]);
    kern.prozess(256, &[], &[], &mut l[..256], &mut r[..256]);
    assert_eq!(st.status().schutz, Schutz::Bereit);
    // Deckel geht weich auf (50 ms), danach voller Pegel 0,5 · +6,5 dB
    kern.prozess(4096, &[], &[], &mut l, &mut r);
    assert!((l[4095] - 0.5 * osynth_modell::db_zu_faktor(6.5) as f32).abs() < 1e-5, "{}", l[4095]);
    assert_eq!(st.status().schutz_grenze_db, 18.0);
    // Schutzgrenze im Betrieb auf +6 dBFS absenken: +7 dBFS (+13 dB Master auf 0,5) löst jetzt aus
    st.befehl(Befehl::SchutzGrenze(6.0));
    p.master.lautstaerke_db = 13.0;
    st.projekt(&p, &quelle());
    st.pflegen();
    assert_eq!(st.status().schutz_grenze_db, 6.0);
    kern.prozess(256, &[], &[], &mut l[..256], &mut r[..256]);
    kern.prozess(256, &[], &[], &mut l[..256], &mut r[..256]);
    assert!(l[..256].iter().all(|&x| x == 0.0));
    assert!(matches!(st.status().schutz, Schutz::Ausgeloest { .. }));
}

/// OSY-17: Eine MIDI-Spur mit gewähltem Port hört nur diese Quelle; Standard hört alle.
/// af-32: Fehlt der gewählte Port (Keyboard abgezogen), hört die Spur alle Quellen, bis er
/// wieder da ist; ein Port, der da ist, aber ausgeschaltet, liefert weiter nichts.
#[test]
fn live_midi_nach_port() {
    let mut p = Projekt::neu("Ports", 120.0);
    let a = p.spur_hinzufuegen("A", SpurArt::Midi).id.clone();
    let (mut st, mut kern) = aufbauen(&p, false);
    st.midi_quellen_setzen(vec![Some("Midi-Bridge:KeyStep (capture)".into()), Some("BLE MIDI 1:out".into())]);
    st.befehl(Befehl::SpurAusgewaehlt { spur_id: Some(a.clone()) });
    st.pflegen();
    let mut l = vec![0f32; 64];
    let mut r = vec![0f32; 64];
    let mut lauf = |kern: &mut Kern, midi: &[crate::MidiEin]| -> Vec<(u8, u8)> {
        kern.prozess(64, &[], midi, &mut l, &mut r);
        kern.graph_mut().unwrap().kanaele[0].midi.ev.iter().map(|e| (e.status, e.d1)).collect()
    };
    let von = |q: u8, t: u8, an: bool| crate::MidiEin { offset: 3, daten: [if an { 0x90 } else { 0x80 }, t, 100], quelle: q };
    // Standard: beide Quellen
    assert_eq!(lauf(&mut kern, &[von(0, 60, true), von(1, 62, true)]), vec![(0x90, 60), (0x90, 62)]);
    lauf(&mut kern, &[von(0, 60, false), von(1, 62, false)]);
    // nur BLE MIDI
    p.spur_mut(&a).unwrap().eingang = Eingang::Midi { port: "BLE MIDI 1:out".into(), kanal: None };
    st.projekt(&p, &quelle());
    st.pflegen();
    assert_eq!(lauf(&mut kern, &[von(0, 60, true), von(1, 62, true)]), vec![(0x90, 62)]);
    lauf(&mut kern, &[von(1, 62, false)]);
    // Gerät abgezogen (Port weder verbunden noch am Server): die Spur hört alle Eingänge (af-32)
    st.midi_vorhanden_setzen(vec!["Midi-Bridge:KeyStep (capture)".into()]);
    st.midi_quellen_setzen(vec![Some("Midi-Bridge:KeyStep (capture)".into()), None]);
    assert_eq!(lauf(&mut kern, &[von(0, 60, true)]), vec![(0x90, 60)]);
    lauf(&mut kern, &[von(0, 60, false)]);
    // ein Kanal-Filter bleibt dabei wirksam: Kanal 2 lässt Kanal 1 nicht durch
    p.spur_mut(&a).unwrap().eingang = Eingang::Midi { port: "BLE MIDI 1:out".into(), kanal: Some(2) };
    st.projekt(&p, &quelle());
    st.pflegen();
    let auf_kanal = |q: u8, k: u8, t: u8| crate::MidiEin { offset: 3, daten: [0x90 | k, t, 100], quelle: q };
    assert_eq!(lauf(&mut kern, &[auf_kanal(0, 0, 60), auf_kanal(0, 1, 67)]), vec![(0x91, 67)]);
    lauf(&mut kern, &[crate::MidiEin { offset: 0, daten: [0x81, 67, 0], quelle: 0 }]);
    p.spur_mut(&a).unwrap().eingang = Eingang::Midi { port: "BLE MIDI 1:out".into(), kanal: None };
    st.projekt(&p, &quelle());
    st.pflegen();
    // wieder da, auf einem anderen Platz: folgt dem Namen, hört wieder nur dieses Gerät
    st.midi_vorhanden_setzen(vec!["BLE MIDI 1:out".into(), "Midi-Bridge:KeyStep (capture)".into()]);
    st.midi_quellen_setzen(vec![Some("BLE MIDI 1:out".into()), Some("Midi-Bridge:KeyStep (capture)".into())]);
    assert_eq!(lauf(&mut kern, &[von(0, 64, true), von(1, 65, true)]), vec![(0x90, 64)]);
    lauf(&mut kern, &[von(0, 64, false)]);
    // am Server da, aber in den Einstellungen ausgeschaltet (nicht verbunden): weiter nichts
    st.midi_quellen_setzen(vec![None, Some("Midi-Bridge:KeyStep (capture)".into())]);
    assert_eq!(lauf(&mut kern, &[von(1, 62, true)]), vec![]);
}

/// af-32: die drei Fälle des Port-Filters.
#[test]
fn midi_quelle_filter_faelle() {
    use crate::steuerung::midi_quelle_filter_pruefen as f;
    let e = |port: &str| Eingang::Midi { port: port.into(), kanal: None };
    let quellen = vec![Some("A".to_string()), None, Some("B".to_string())];
    let vorhanden = vec!["A".to_string(), "B".to_string(), "Aus".to_string()];
    assert_eq!(f(&Eingang::Standard, &quellen, &vorhanden), 0);
    assert_eq!(f(&e(""), &quellen, &vorhanden), 0);
    assert_eq!(f(&e("A"), &quellen, &vorhanden), 1);
    assert_eq!(f(&e("B"), &quellen, &vorhanden), 3);
    assert_eq!(f(&e("Aus"), &quellen, &vorhanden), u32::MAX, "ausgeschaltet: nichts");
    assert_eq!(f(&e("Weg"), &quellen, &vorhanden), 0, "abgezogen: alle");
    assert!(crate::FEHLENDER_MIDI_PORT_HOERT_ALLE);
}

#[test]
fn ports_lesbar_und_geordnet() {
    use crate::treiber::{eingang_ordnung, midi_plaetze, port_lesbar};
    let p = port_lesbar("Komplete Audio 6 MK2 Analog Stereo Input 1/2:capture_AUX0");
    assert_eq!((p.geraet.as_str(), p.kanal.as_str()), ("Komplete Audio 6 MK2 Analog Stereo Input 1/2", "AUX0"));
    let m = port_lesbar("Midi-Bridge:Komplete Audio 6 MK2: MIDI 1 (capture)");
    assert_eq!((m.geraet.as_str(), m.kanal.as_str()), ("Komplete Audio 6 MK2", "MIDI 1"));
    let m = port_lesbar("Midi-Bridge:Midi Through: Port-0 (capture)");
    assert_eq!((m.geraet.as_str(), m.kanal.as_str()), ("Midi Through", "Port-0"));
    assert_eq!(port_lesbar("BLE MIDI 1:out").geraet, "BLE MIDI 1");

    // Stevens Rechner (30.11.): Onboard-Audio kommt in JACK zuerst, das Interface danach
    let auf: Vec<String> = [
        "Internes Audio Pro:capture_AUX0",
        "Internes Audio Pro:capture_AUX1",
        "Komplete Audio 6 MK2 Analog Stereo Input 1/2:capture_FL",
        "Komplete Audio 6 MK2 Analog Stereo Input 1/2:capture_FR",
        "Komplete Audio 6 MK2 Analog Stereo Input 1/2:capture_AUX0",
    ]
    .map(String::from)
    .to_vec();
    // automatisch: das Gerät, das wie der Ausgang heißt, zuerst („Eingang 1–2“ = Interface 1–2)
    let o = eingang_ordnung(&auf, Some("Komplete Audio 6 MK2 Analog Stereo 1/2"), None);
    assert_eq!(o[0], auf[2]);
    assert_eq!(o[3], auf[0]);
    assert_eq!(o.len(), 5);
    // gewählt
    let o = eingang_ordnung(&auf, Some("Komplete Audio 6 MK2 Analog Stereo 1/2"), Some("Internes Audio Pro"));
    assert_eq!(o[0], auf[0]);
    // unbekanntes Gerät gewählt, kein Ausgang: JACK-Reihenfolge
    assert_eq!(eingang_ordnung(&auf, None, Some("weg")), auf);

    // MIDI-Plätze bleiben stabil, abgeschaltete und abgezogene werden frei
    let mut pl = Vec::new();
    let q = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    midi_plaetze(&mut pl, &q(&["A", "B", "C"]), &[]);
    assert_eq!(&pl[..3], &[Some("A".into()), Some("B".into()), Some("C".into())]);
    midi_plaetze(&mut pl, &q(&["A", "C", "D"]), &q(&["A"]));
    assert_eq!(&pl[..3], &[Some("D".into()), None, Some("C".into())]);
    assert_eq!(pl.len(), crate::gemeinsam::MIDI_QUELLEN);
}

/// Auftrag 0278: OSYNTH öffnet kein Aufnahmegerät, nur weil es läuft. Ein Eingang wird erst
/// verbunden, wenn eine Audiospur scharf ist oder mithört, und dann nur dieser.
#[test]
fn eingaenge_nur_wenn_eine_spur_sie_braucht() {
    use crate::treiber::{eingang_ordnung, eingang_ziele};
    let aufbauen8 = |p: &Projekt| {
        let opt = SteuerOptionen {
            kern: KernOptionen { frist: Frist::Fest(1_000_000_000), eingaenge: 8, ausgang_db: 0.0, einblenden: false, klick: false, kopfhoerer: false, deckel_db: 0.0, schutz_grenze_db: crate::SCHUTZ_GRENZE_STANDARD_DB, auto_mithoeren: true },
            aufnahme_ordner: None,
            lautheit: false,
            aufnahme_korrektur: 0,
        };
        let (mut st, kern) = paar(48000, opt);
        st.projekt(p, &quelle());
        st.warten(Duration::from_secs(5)).unwrap();
        (st, kern)
    };
    // Stevens Projekt vom 01.12.: Instrument und Audiospur, nichts scharf: kein Eingang
    let mut p = Projekt::neu("Eingänge", 120.0);
    let midi = p.spur_hinzufuegen("MIDI 1", SpurArt::Midi).id.clone();
    let a = p.spur_hinzufuegen("Gesang", SpurArt::Audio).id.clone();
    let b = p.spur_hinzufuegen("Gitarre", SpurArt::Audio).id.clone();
    let (mut st, _kern) = aufbauen8(&p);
    assert_eq!(st.eingaenge_gebraucht(), 0, "nichts scharf, kein Mithören");
    fn setzen(p: &mut Projekt, id: &str, f: impl Fn(&mut Spur)) {
        f(p.spuren.iter_mut().find(|s| s.id == id).unwrap())
    }
    // scharfe Instrumentenspur: braucht MIDI, keinen Audio-Eingang
    setzen(&mut p, &midi, |s| s.aufnahme = true);
    st.projekt(&p, &quelle());
    assert_eq!(st.eingaenge_gebraucht(), 0, "Instrumentenspur");
    // scharfe Audiospur mit Standard-Eingang: Eingang 1–2
    setzen(&mut p, &a, |s| s.aufnahme = true);
    st.projekt(&p, &quelle());
    assert_eq!(st.eingaenge_gebraucht(), 0b11);
    // Mithören auf Eingang 4 (mono) dazu
    setzen(&mut p, &b, |s| {
        s.mithoeren = true;
        s.eingang = Eingang::Audio { erster: 3, stereo: false };
    });
    st.projekt(&p, &quelle());
    assert_eq!(st.eingaenge_gebraucht(), 0b1011);
    // Eingang, den es nicht gibt (Gerät abgezogen): nichts verbinden
    setzen(&mut p, &b, |s| s.eingang = Eingang::Audio { erster: 7, stereo: true });
    st.projekt(&p, &quelle());
    assert_eq!(st.eingaenge_gebraucht(), 0b11);
    // Headset als Ausgang: Eingang 1 ist sein Mikrofon (ein Kanal), Eingang 2 gehört schon der
    // nächsten Karte. Der Standard-Eingang bleibt im ersten Gerät: nur Eingang 1.
    setzen(&mut p, &b, |s| s.mithoeren = false);
    st.eingangsgeraet_setzen(1);
    assert_eq!(st.eingaenge_gebraucht(), 0b1, "kein Paar über zwei Geräte");
    st.eingangsgeraet_setzen(6);
    assert_eq!(st.eingaenge_gebraucht(), 0b11);
    // alles wieder aus: Eingänge lösen
    setzen(&mut p, &a, |s| s.aufnahme = false);
    setzen(&mut p, &b, |s| s.mithoeren = false);
    st.projekt(&p, &quelle());
    assert_eq!(st.eingaenge_gebraucht(), 0);

    // Verkabelung dazu: Headset als Ausgang, Interface als gewähltes Eingangsgerät
    let auf: Vec<String> = [
        "HyperX Cloud III Wireless Mono:capture_MONO",
        "Internes Audio Pro:capture_AUX0",
        "Internes Audio Pro:capture_AUX1",
        "Komplete Audio 6 MK2 Analog Stereo Input 1/2:capture_FL",
        "Komplete Audio 6 MK2 Analog Stereo Input 1/2:capture_FR",
    ]
    .map(String::from)
    .to_vec();
    let o = eingang_ordnung(&auf, Some("HyperX Cloud III Wireless Analoges Stereo"), Some("Komplete Audio 6 MK2 Analog Stereo Input 1/2"));
    assert!(eingang_ziele(&o, 5, 0).iter().all(Option::is_none), "ohne Bedarf bleibt jedes Aufnahmegerät zu");
    assert_eq!(eingang_ziele(&o, 5, 0b11), vec![Some(auf[3].as_str()), Some(auf[4].as_str()), None, None, None], "nur das Interface, nicht das Headset-Mikrofon");
    let stand = |ein: &[String]| crate::treiber::Verkabelt { ein: ein.to_vec(), ..Default::default() };
    assert_eq!(stand(&o).erstes_geraet(), 2, "Interface zuerst: zwei Eingänge");
    let wie_ausgang = eingang_ordnung(&auf, Some("HyperX Cloud III Wireless Analoges Stereo"), None);
    assert_eq!(stand(&wie_ausgang).erstes_geraet(), 1, "Headset-Mikrofon zuerst: ein Eingang");
    assert_eq!(stand(&[]).erstes_geraet(), usize::MAX);
    assert_eq!(crate::steuerung::standard_eingaenge(8, 1), 1);
    assert_eq!(crate::steuerung::standard_eingaenge(8, usize::MAX), 2);
    assert_eq!(crate::steuerung::standard_eingaenge(1, 6), 1);
    assert_eq!(crate::steuerung::standard_eingaenge(0, 6), 0);
    // mehr Ports als Geräte-Eingänge, Bits jenseits der Ports: nichts
    assert_eq!(eingang_ziele(&o[..1], 3, u32::MAX), vec![Some(auf[3].as_str()), None, None]);
}

#[test]
fn midi_mehrerer_quellen_zeitlich_geordnet() {
    let e = |o: u32, q: u8, t: u8| crate::MidiEin { offset: o, daten: [0x90, t, 1], quelle: q };
    let mut v = vec![e(5, 0, 1), e(9, 0, 2), e(0, 1, 3), e(5, 1, 4), e(9, 1, 5)];
    assert_no_alloc::assert_no_alloc(|| crate::treiber::einfuegend_sortieren(&mut v));
    assert_eq!(v.iter().map(|x| x.daten[1]).collect::<Vec<_>>(), vec![3, 1, 4, 2, 5], "stabil: gleiche Zeit in Quellen-Reihenfolge");
}

/// Eigenes Gerät (OSY-29) in der Kette: Kaputte Werte aus Quelle oder hinter dem Gerät lösen den
/// Schutz aus (bei Gerät mit Gerätenamen), und das Gerät selbst überlebt ohne vergifteten Zustand.
/// Nach dem Zurücksetzen spielt die Spur wieder.
#[test]
fn schutz_hinter_eigenem_geraet() {
    // 1) NaN/Inf aus der Quelle werden vor dem Gerät abgefangen (K5: kein vergifteter Filterzustand)
    for (wert, grund) in [(f32::NAN, "NaN auf Lead"), (f32::INFINITY, "Inf auf Lead"), (1e35, "Pegel +700,0 dBFS auf Lead")] {
        let mut p = audio_projekt();
        p.spuren[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
        p.spuren[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor).umgangen = true;
        let (mut st, mut kern) = aufbauen(&p, false);
        let mut l = vec![0f32; 256];
        let mut r = vec![0f32; 256];
        kern.prozess(256, &[], &[], &mut l, &mut r); // Graph übernehmen
        assert!(matches!(kern.graph_mut().unwrap().kanaele[0].geraete[0].art, crate::graph::GeraetArt::Eigen(_)));
        kaputt_einlegen(&mut kern, 0, (1000, wert));
        kaputt_einlegen(&mut kern, 1, (0, 0.25));
        st.befehl(Befehl::Abspielen);
        st.pflegen();
        kern.prozess(256, &[], &[], &mut l, &mut r);
        kern.prozess(256, &[], &[], &mut l, &mut r);
        assert!((l[255] - 0.75).abs() < 1e-4, "{}", l[255]);
        // Block 768..1024 enthält den kaputten Wert: ganzer Block still, Spur stumm geschaltet
        kern.prozess(256, &[], &[], &mut l, &mut r);
        kern.prozess(256, &[], &[], &mut l, &mut r);
        assert!(l.iter().chain(r.iter()).all(|&x| x == 0.0), "Block mit {wert} nicht still");
        assert!(kern.graph_mut().unwrap().kanaele[0].defekt);
        let ev = st.ereignisse();
        assert!(ev.contains(&Ereignis::SchutzAusgeloest { grund: grund.into() }), "{ev:?}");
        // Zurücksetzen: der Zustand des Geräts ist gelöscht, die Spur spielt wieder sauber
        st.befehl(Befehl::SchutzZuruecksetzen);
        st.pflegen();
        for _ in 0..40 {
            kern.prozess(256, &[], &[], &mut l, &mut r);
            assert!(l.iter().chain(r.iter()).all(|x| x.is_finite()));
        }
        assert_eq!(st.status().schutz, Schutz::Bereit, "{wert}: der Schutz hat nach dem Zurücksetzen wieder ausgelöst");
        assert!(!kern.graph_mut().unwrap().kanaele[0].defekt);
        assert!((l[255] - 0.75).abs() < 1e-4, "nach Zurücksetzen {}", l[255]);
    }
    // 2) Übersteuerung erst HINTER dem eigenen Gerät (Eingang 600 < +60 dBFS, EQ +12 dB → > +60 dBFS):
    //    Schutz nennt das eigene Gerät („aus Kanal-EQ auf Lead“).
    let mut p = audio_projekt();
    let eq = p.spuren[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
    eq.eigen.as_mut().unwrap().setzen(eq_param::AUSGANG, 12.0);
    let (mut st, mut kern) = aufbauen(&p, false);
    let mut l = vec![0f32; 256];
    let mut r = vec![0f32; 256];
    kern.prozess(256, &[], &[], &mut l, &mut r);
    kaputt_einlegen(&mut kern, 0, (1000, 600.0));
    kaputt_einlegen(&mut kern, 1, (0, 0.25));
    st.befehl(Befehl::Abspielen);
    st.pflegen();
    for _ in 0..4 {
        kern.prozess(256, &[], &[], &mut l, &mut r);
    }
    assert!(l.iter().chain(r.iter()).all(|&x| x == 0.0), "Block nach EQ-Übersteuerung nicht still");
    assert!(kern.graph_mut().unwrap().kanaele[0].defekt);
    let ev = st.ereignisse();
    assert!(
        ev.iter().any(|e| matches!(e, Ereignis::SchutzAusgeloest { grund } if grund.contains("aus Kanal-EQ auf Lead"))),
        "Gerätename fehlt im Schutzgrund: {ev:?}"
    );
}

#[test]
fn steuerung_schnellpfad_fader_und_folgeaenderungen() {
    let mut p = audio_projekt();
    p.spuren[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::Werkzeug);
    let (mut st, mut kern) = aufbauen(&p, false);
    let mut l = vec![0f32; 256];
    let mut r = vec![0f32; 256];
    kern.prozess(256, &[], &[], &mut l, &mut r);
    kaputt_einlegen(&mut kern, 0, (0, 0.25));
    kaputt_einlegen(&mut kern, 1, (0, 0.25));
    st.befehl(Befehl::Abspielen);
    st.pflegen();
    let gen0 = st.kern_generation();

    // 1. Fader-Drag auf dem Schnellpfad: keine Neu-Generation, Pegel folgt exakt
    p.spuren[0].kanal.lautstaerke_db = -6.0;
    p.spuren[0].kanal.sends[0].pegel_db = -6.0;
    st.projekt(&p, &quelle());
    assert_eq!(st.kern_generation(), gen0);
    kern.prozess(256, &[], &[], &mut l, &mut r);
    kern.prozess(256, &[], &[], &mut l, &mut r);
    let f6 = osynth_modell::db_zu_faktor(-6.0) as f32;
    let erwartet = 0.25 * f6 + 0.25 * f6 * f6 + 0.25;
    assert!((l[255] - erwartet).abs() < 1e-4, "ist={} soll={erwartet}", l[255]);

    // 2. Stumm- und Solo-Umschaltung direkt nach Fader-Drag wirkt sofort
    p.spuren[1].kanal.solo = true;
    st.projekt(&p, &quelle());
    assert_eq!(st.kern_generation(), gen0);
    kern.prozess(256, &[], &[], &mut l, &mut r);
    kern.prozess(256, &[], &[], &mut l, &mut r);
    assert!((l[255] - 0.25).abs() < 1e-4, "Solo Spur 1: {}", l[255]);

    p.spuren[1].kanal.solo = false;
    st.projekt(&p, &quelle());
    kern.prozess(256, &[], &[], &mut l, &mut r);
    kern.prozess(256, &[], &[], &mut l, &mut r);
    assert!((l[255] - erwartet).abs() < 1e-4, "Solo aus: {}", l[255]);

    // 3. Strukturänderung (neuer Bus) löst weiterhin sauberen Neuaufbau aus
    p.bus_hinzufuegen("Neu");
    st.projekt(&p, &quelle());
    st.pflegen();
    kern.prozess(256, &[], &[], &mut l, &mut r);
    assert!(st.kern_generation() > gen0, "Strukturänderung muss Graph neu bauen");
}
