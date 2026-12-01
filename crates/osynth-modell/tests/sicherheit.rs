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
    assert!(p.als_json_geprueft().is_ok());

    p.tempo = f64::NAN;
    assert!(p.als_json_geprueft().is_err());

    let mut p2 = Projekt::neu("Probe2", 120.0);
    p2.master.lautstaerke_db = f64::INFINITY;
    assert!(p2.als_json_geprueft().is_err());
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
