//! Regressionstests für Befunde K3 (`Inhalt`-Validierung) und W13a (`Projekt` mit NaN).

use osynth_modell::{Inhalt, Notenskala, Projekt, SpurArt, TonleiterArt};

#[test]
fn inhalt_lehnt_path_traversal_und_ungueltiges_json_ab() {
    for boese in [
        r#""""#,
        r#""a""#,
        r#""aä""#,
        r#""00/etc/passwd""#,
        r#""..../ausserhalb.txt""#,
        r#""ZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZ""#,
        r#""0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde""#, // 63 Zeichen
    ] {
        let erg: Result<Inhalt, _> = serde_json::from_str(boese);
        assert!(erg.is_err(), "ungültiger Inhalt {boese} darf nicht deserialisiert werden");
    }

    let ok = Inhalt::von_bytes(b"hallo");
    let json = serde_json::to_string(&ok).unwrap();
    let neu: Inhalt = serde_json::from_str(&json).unwrap();
    assert_eq!(neu, ok);
}

#[test]
fn projekt_mit_nan_wird_von_als_json_geprueft_abgelehnt() {
    let mut p = Projekt::neu("Probe", 120.0);
    let s = p.spur_hinzufuegen("Synth", SpurArt::Midi);
    s.kanal.eigenes_geraet_hinzufuegen(osynth_modell::EigenArt::KanalEq);
    s.clip_hinzufuegen(
        "Take",
        0.0,
        4.0,
        osynth_modell::ClipInhalt::Midi(osynth_modell::MidiClip {
            noten: vec![osynth_modell::Note {
                tonhoehe: 60,
                start: 0.0,
                laenge: 1.0,
                anschlag: 100,
                kanal: 0,
                stumm: false,
            }],
            regler: vec![osynth_modell::ReglerSpur {
                art: osynth_modell::ReglerArt::MODULATION,
                kanal: 0,
                punkte: vec![osynth_modell::ReglerPunkt { zeit: 0.5, wert: 64 }],
            }],
            skala: None,
        }),
    );
    let geprueft = p.als_json_geprueft().expect("gültiges Projekt");
    assert_eq!(geprueft, p.als_json(), "als_json_geprueft muss bytegleich zu als_json sein");

    let mut p_nan = p.clone();
    p_nan.tempo = f64::NAN;
    assert!(p_nan.als_json_geprueft().is_err());

    let mut p_inf = p.clone();
    p_inf.master.lautstaerke_db = f64::INFINITY;
    assert!(p_inf.als_json_geprueft().is_err());

    let mut p_neg_inf = p.clone();
    p_neg_inf.spuren[0].kanal.pan = f64::NEG_INFINITY;
    assert!(p_neg_inf.als_json_geprueft().is_err());

    // Auch verschachtelte f64-Felder in Noten, CC-Punkten und Option<f64> werden abgewiesen
    let mut p_note_nan = p.clone();
    if let osynth_modell::ClipInhalt::Midi(m) = &mut p_note_nan.spuren[0].clips[0].inhalt {
        m.noten[0].start = f64::NAN;
    }
    assert!(p_note_nan.als_json_geprueft().is_err());

    let mut p_cc_inf = p.clone();
    if let osynth_modell::ClipInhalt::Midi(m) = &mut p_cc_inf.spuren[0].clips[0].inhalt {
        m.regler[0].punkte[0].zeit = f64::INFINITY;
    }
    assert!(p_cc_inf.als_json_geprueft().is_err());

    let mut p_opt_nan = p.clone();
    p_opt_nan.spuren[0].hoehe = Some(f32::NAN);
    assert!(p_opt_nan.als_json_geprueft().is_err());
}

#[test]
fn notenskala_vorrang_clip_ueber_spur_ueber_projekt() {
    let mut p = Projekt::neu("Skala", 120.0);
    p.tonart = Some("F-Moll".into());
    let s = p.spur_hinzufuegen("Lead", SpurArt::Midi);
    let cid = s
        .clip_hinzufuegen("Melodie", 0.0, 4.0, osynth_modell::ClipInhalt::Midi(Default::default()))
        .id
        .clone();

    assert_eq!(p.notenskala_fuer_clip(&cid), Some(Notenskala::neu(5, TonleiterArt::Moll)));

    p.spuren[0].skala = Some(Notenskala::neu(2, TonleiterArt::Dorisch));
    assert_eq!(p.notenskala_fuer_clip(&cid), Some(Notenskala::neu(2, TonleiterArt::Dorisch)));

    if let osynth_modell::ClipInhalt::Midi(m) = &mut p.spuren[0].clips[0].inhalt {
        m.skala = Some(Notenskala::neu(0, TonleiterArt::PentatonikMoll));
    }
    assert_eq!(
        p.notenskala_fuer_clip(&cid),
        Some(Notenskala::neu(0, TonleiterArt::PentatonikMoll))
    );
}
