//! Rückfalltests für Engine-Befunde:
//! - K4: Gleichnamige Aufnahmespuren überschreiben sich nicht; doppeltes `Befehl::Aufnahme` stört nicht.
//! - W3a: Bandmaschine-Gibbs-Überschwinger hinter dem Master kann Ausgangsschutz nicht umgehen.
//! - W8: Neue leere Spur während laufender Wiedergabe (mit Plugin-Latenz) unterbricht nicht.
//! - +18 dBFS Standardgrenze & einstellbare Schutzgrenze (inkl. Übernahme bei `neu_aufsetzen`).
mod hilfe;
use hilfe::*;
use osynth_engine::{Befehl, Ereignis, PruefOptionen, Pruefstand, SCHUTZ_GRENZE_STANDARD_DB, Schutz};
use osynth_modell::*;
use std::time::{Duration, Instant};

#[test]
fn gleichnamige_aufnahmespuren_ueberschreiben_sich_nicht() {
    let d = ordner("k4-aufnahme-kollision");
    let rec_ordner = d.join("rec");
    let mut p = Projekt::neu("K4", 120.0);
    p.metronom.einzaehler_takte = 0;
    for (i, erster) in [0u16, 1].into_iter().enumerate() {
        let s = p.spur_hinzufuegen("Gesang", SpurArt::Audio);
        s.aufnahme = true;
        s.eingang = Eingang::Audio { erster, stereo: false };
        assert_eq!(s.name, "Gesang", "Spur {i}");
    }
    let mut ps = Pruefstand::mit(
        SR,
        Box::new(Quelle(d.clone())),
        PruefOptionen {
            eingaenge: 2,
            aufnahme_ordner: Some(rec_ordner.clone()),
            metronom: false,
            ..Default::default()
        },
    );
    ps.projekt(&p);
    ps.warten(Duration::from_secs(5)).unwrap();
    ps.befehl(Befehl::Aufnahme);
    // Zweites Befehl::Aufnahme während laufender Aufnahme wird ignoriert (K4)
    ps.befehl(Befehl::Aufnahme);
    ps.pflegen();

    let ein0 = vec![0.25f32; 256];
    let ein1 = vec![-0.75f32; 256];
    let mut l = vec![0f32; 256];
    let mut r = vec![0f32; 256];
    for _ in 0..20 {
        ps.block_mit(&[&ein0, &ein1], &[], &mut l, &mut r);
    }
    ps.befehl(Befehl::Stop);
    ps.block_mit(&[&ein0, &ein1], &[], &mut l, &mut r);

    let ende = Instant::now() + Duration::from_secs(5);
    let mut fertig = Vec::new();
    while fertig.len() < 2 && Instant::now() < ende {
        for ev in ps.ereignisse() {
            if let Ereignis::AudioAufgenommen { spur_id, datei, .. } = ev {
                fertig.push((spur_id, datei));
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(fertig.len(), 2, "erwartet 2 aufgenommene Dateien, bekam {fertig:?}");
    assert_ne!(fertig[0].1, fertig[1].1, "beide Spuren schrieben in dieselbe Datei!");

    for (spur_id, pfad) in &fertig {
        let mut r = hound::WavReader::open(pfad).expect("WAV lesbar");
        let s: Vec<f32> = r.samples::<f32>().map(Result::unwrap).collect();
        assert!(!s.is_empty(), "WAV leer: {pfad:?}");
        let soll = if *spur_id == p.spuren[0].id { 0.25 } else { -0.75 };
        assert!(
            (s[s.len() / 2] - soll).abs() < 1e-4,
            "Spur {spur_id}: falscher Inhalt {} statt {soll} ({pfad:?})",
            s[s.len() / 2]
        );
    }
}

#[test]
fn bandmaschine_gibbs_ueberschwinger_wird_vom_ausgangsschutz_gefangen() {
    let d = ordner("w3-band-gibbs-schutz");
    // Rechteckwelle mit Amplitude 1,92 (+5,67 dBFS): bei Schutzgrenze +6 dBFS (1,995)
    // liegt sie im Kern unter der Grenze, aber der Sinc-Resampler der Bandmaschine schwingt
    // an der Flanke auf ~2,26 (> +6 dBFS) über → Schutz muss jetzt greifen (W3a)!
    let mut rechteck = vec![0.0f32; SR as usize / 2];
    for (i, x) in rechteck.iter_mut().enumerate() {
        *x = if (i / 64) % 2 == 0 { 0.96 } else { -0.96 };
    }
    let sample = wav(&d, "rechteck.wav", &[rechteck.clone(), rechteck], SR);
    let mut p = Projekt::neu("BandSchutz", 120.0);
    p.varispeed = Varispeed { an: true, modus: VarispeedModus::Band, prozent: 25.0, ..Default::default() };
    let t = p.spur_hinzufuegen("Rechteck", SpurArt::Audio);
    let mut a = AudioClip::neu(sample);
    a.ohne_kantenblende = true;
    t.clip_hinzufuegen("R", 0.0, 2.0, ClipInhalt::Audio(a));
    // +6,02 dB → 0,96 · 2 = 1,92 (+5,67 dBFS < +6,0 dBFS)
    p.master.lautstaerke_db = 6.02;

    let mut ps = Pruefstand::mit(
        SR,
        Box::new(Quelle(d.clone())),
        PruefOptionen {
            metronom: false,
            schutz_grenze_db: 6.0,
            ..Default::default()
        },
    );
    starten(&mut ps, &p);
    let [l, r] = ps.rendern(4096, 256);
    assert!(
        matches!(ps.status().schutz, Schutz::Ausgeloest { .. }),
        "Ausgangsschutz hat Bandmaschinen-Gibbs-Überschwinger durchgelassen!"
    );
    // Der Block, in dem der Überschwinger auftritt, darf nicht über der Grenze am Ausgang ankommen
    let max_aus = l.iter().chain(&r).fold(0.0f32, |m, &x| m.max(x.abs()));
    assert!(max_aus <= 2.0, "Überschwinger {max_aus} erreichte den Ausgang!");
}

#[test]
fn neue_leere_spur_unterbricht_wiedergabe_mit_latenz_nicht() {
    let d = ordner("w8-leere-spur-latenz");
    let dc = vec![0.4f32; SR as usize * 2];
    let sample = wav(&d, "dc.wav", &[dc.clone(), dc], SR);
    let mut p = Projekt::neu("W8", 120.0);
    let t = p.spur_hinzufuegen("Signal", SpurArt::Audio);
    let mut a = AudioClip::neu(sample);
    a.ohne_kantenblende = true;
    t.clip_hinzufuegen("C", 0.0, 4.0, ClipInhalt::Audio(a));
    // Nicht geladenes Dummy-Plugin mit vorgegebener Latenz von 2048 Samples
    let pl_id = t.kanal.plugin_hinzufuegen(PluginFormat::Clap, "/nicht/da.clap", "dummy", "Dummy").id.clone();

    let mut ps = Pruefstand::mit(
        SR,
        Box::new(Quelle(d.clone())),
        PruefOptionen { metronom: false, ..Default::default() },
    );
    ps.latenz_vorgeben(&pl_id, Some(2048));
    ps.projekt(&p);
    ps.warten(Duration::from_secs(5)).unwrap();
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();

    // Vorlauf der Latenz abwarten, dann läuft das Signal konstant bei 0,4
    let _ = ps.rendern(4096, 256);
    let [l_vor, _] = ps.rendern(512, 256);
    assert!(l_vor.iter().all(|&x| (x - 0.4).abs() < 1e-4), "vorher kein konstantes Signal");

    // Jetzt während der Wiedergabe eine neue leere Spur hinzufügen
    p.spur_hinzufuegen("Leer", SpurArt::Audio);
    ps.projekt(&p);
    ps.warten(Duration::from_secs(5)).unwrap();

    // Das laufende Signal darf NICHT global stummgeschaltet werden (kein 2048-Sample-Loch!)
    let [l_nach, _] = ps.rendern(4096, 256);
    let min_pegel = l_nach.iter().fold(f32::INFINITY, |m, &x| m.min(x.abs()));
    assert!(
        min_pegel > 0.35,
        "Neue leere Spur hat laufende Wiedergabe stummgeschaltet (min={min_pegel})"
    );
}

#[test]
fn schutzgrenze_standard_18_db_und_ueberlebt_neu_aufsetzen() {
    let d = ordner("schutz-18db-standard");
    let mut ps = Pruefstand::mit(
        SR,
        Box::new(Quelle(d.clone())),
        PruefOptionen { metronom: false, ..Default::default() },
    );
    assert_eq!(ps.status().schutz_grenze_db, SCHUTZ_GRENZE_STANDARD_DB);
    assert_eq!(SCHUTZ_GRENZE_STANDARD_DB, 18.0);
    ps.befehl(Befehl::SchutzGrenze(12.0));
    ps.pflegen();
    assert_eq!(ps.status().schutz_grenze_db, 12.0);
    // Neu-Verbinden (andere Abtastrate) muss die eingestellte Schutzgrenze behalten
    ps.neu_aufsetzen(44100);
    assert_eq!(ps.status().schutz_grenze_db, 12.0);
}

#[test]
fn unbekanntes_eigenes_geraet_wird_latenzfrei_umgangen() {
    let d = ordner("unbekanntes-eigen-geraet");
    let sig = vec![0.35f32; SR as usize];
    let sv = wav(&d, "konstant.wav", &[sig.clone(), sig], SR);

    // Referenz ohne unbekanntes Gerät
    let mut p_ref = Projekt::neu("Ref", 120.0);
    let s_ref = p_ref.spur_hinzufuegen("A", SpurArt::Audio);
    let mut ac = AudioClip::neu(sv.clone());
    ac.ohne_kantenblende = true;
    s_ref.clips.push(Clip {
        id: "c1".into(),
        name: "c1".into(),
        position: 0.0,
        laenge: 2.0,
        farbe: None,
        stumm: false,
        inhalt: ClipInhalt::Audio(ac),
        schleife: None,
    });
    let mut ps_ref = Pruefstand::mit(SR, Box::new(Quelle(d.clone())), PruefOptionen { metronom: false, ..Default::default() });
    ps_ref.projekt(&p_ref);
    ps_ref.warten(Duration::from_secs(5)).unwrap();
    ps_ref.befehl(Befehl::Abspielen);
    let [ref_l, ref_r] = ps_ref.rendern(1024, 256);

    // Gleiches Projekt mit unbekanntem eigenem Gerät auf Spur und Master
    let mut p_unb = p_ref.clone();
    let unb = osynth_modell::EigenGeraet::aus_json(r#"{"art":"zukunft_effekt_v9","mix":1.0,"stufe":7}"#).unwrap();
    assert!(unb.unbekannt().is_some());
    let pl1 = p_unb.spuren[0].kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::KanalEq);
    pl1.name = "Zukunft FX".into();
    pl1.eigen = Some(unb.clone());
    let pl2 = p_unb.master.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::KanalEq);
    pl2.name = "Zukunft Master".into();
    pl2.eigen = Some(unb);

    let mut ps_unb = Pruefstand::mit(SR, Box::new(Quelle(d.clone())), PruefOptionen { metronom: false, ..Default::default() });
    ps_unb.projekt(&p_unb);
    ps_unb.warten(Duration::from_secs(5)).unwrap();
    assert!(ps_unb.status().plugins.is_empty(), "unbekanntes eigenes Gerät darf keinen Worker starten");
    ps_unb.befehl(Befehl::Abspielen);
    let [unb_l, unb_r] = ps_unb.rendern(1024, 256);

    assert_eq!(unb_l, ref_l, "unbekanntes Gerät muss bitgenau und latenzfrei umgangen werden (L)");
    assert_eq!(unb_r, ref_r, "unbekanntes Gerät muss bitgenau und latenzfrei umgangen werden (R)");
}

#[test]
fn feindliche_tempoclips_und_flex_marker_haengen_oder_oomen_nicht() {
    let d = ordner("sech5-tempoclips-flex-oom");
    let sv = wav(&d, "sec.wav", &gleich(0.2, 0.2, 1.0), SR);
    let mut p = Projekt::neu("Feindlich", 120.0);

    // Spur 1: Tempoclip mit quell_tempo=1e-6 bei position=1e9 und Tempowechsel im Clip
    let s1 = p.spur_hinzufuegen("TempoHang", SpurArt::Audio);
    let mut a1 = AudioClip::neu(sv.clone());
    a1.folgt_tempo = true;
    a1.quell_tempo = Some(1e-6);
    a1.wiederholen = true;
    s1.clip_hinzufuegen("Hang", 1e9, 100.0, ClipInhalt::Audio(a1));

    // Spur 2: Feindlicher FlexMarker (ziel_s = 1e10 -> 480 Bio. Frames ohne Limit)
    let s2 = p.spur_hinzufuegen("FlexOom", SpurArt::Audio);
    let mut a2 = AudioClip::neu(sv);
    a2.flex = true;
    a2.flex_marker = vec![FlexMarker { quelle_s: 0.5, ziel_s: 1e10 }];
    a2.halbtoene = 10_000.0;
    s2.clip_hinzufuegen("Oom", 0.0, 4.0, ClipInhalt::Audio(a2));

    let mut ps = pruefstand(&d);
    ps.projekt(&p);
    // Warten bis Samples fertig/abgelehnt sind (darf weder OOMen noch hängen)
    ps.warten(Duration::from_secs(5)).expect("Werkstatt darf bei abgelehntem Flex-Limit nicht steckenbleiben");

    // Jetzt Tempowechsel mitten in den [1e9, 1e9+100]-Clip einfügen (vorher synchrone Endlosschleife!)
    p.tempo_punkte = vec![TempoPunkt { schlag: 1e9 + 50.0, bpm: 60.0, rampe: false }];
    let t0 = Instant::now();
    ps.projekt(&p);
    assert!(t0.elapsed() < Duration::from_secs(1), "ps.projekt hing bei feindlichem Tempoclip: {:?}", t0.elapsed());
    ps.warten(Duration::from_secs(5)).expect("zweiter Abgleich muss enden");
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    let [l, r] = ps.rendern(512, 256);
    assert!(l.iter().chain(&r).all(|v| v.is_finite()), "nicht-endliche Ausgabe");
}
