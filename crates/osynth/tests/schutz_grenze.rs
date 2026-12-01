//! Ausgangsschutz +18 dBFS Standard, Einstellung im Dialog (Audio → Schutz), Persistenz über
//! Neustart und nachsichtiges Lesen von `rechte_maustaste` (W13b).
//! Läuft durch die echte App ohne Audio-Gerät (nie hörbar).
mod pruefhilfe;
use eframe::egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use osynth::einstellungen;
use osynth::einstellungen_dialog::Reiter;
use osynth_engine::SCHUTZ_GRENZE_STANDARD_DB;
use pruefhilfe::*;

#[test]
fn ausgangsschutz_standard_18_db_und_einstellbar_im_dialog() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let cfg = tmp.path().join("cfg").join("einstellungen.json");
    // SAFETY: dieser Test läuft im eigenen Integrations-Testprozess
    unsafe { std::env::set_var(einstellungen::PFAD_VARIABLE, &cfg) };

    let mut pr = starten(tmp.path());
    assert_eq!(pr.app().einstellungen().schutz_grenze_db(), SCHUTZ_GRENZE_STANDARD_DB);
    assert_eq!(SCHUTZ_GRENZE_STANDARD_DB, 18.0);
    pr.bis(3.0, "Engine meldet +18 dBFS Standardgrenze", |a| (a.status().schutz_grenze_db - 18.0).abs() < 1e-6);

    // Einstellungen öffnen → Reiter Audio → Schutzgrenze per Mausrad absenken
    pr.taste(Key::Comma, STRG);
    assert_eq!(pr.app().einstellungen_dialog(), Some(Reiter::Allgemein));
    pr.klick_auf("Audio");
    assert_eq!(pr.app().einstellungen_dialog(), Some(Reiter::Audio));
    let feld = pr
        .h
        .query_all_by_label_contains("Ausgangsschutz +18")
        .last()
        .expect("Feld Ausgangsschutz +18 dBFS fehlt")
        .rect()
        .center();
    // 3 Rasten nach unten: +18 → +15 dBFS
    for _ in 0..3 {
        pr.mausrad(feld, -1.0, Modifiers::NONE);
    }
    assert_eq!(pr.app().einstellungen().schutz_grenze_db(), 15.0);
    pr.bis(3.0, "Engine übernimmt +15 dBFS sofort", |a| (a.status().schutz_grenze_db - 15.0).abs() < 1e-6);
    // Warten bis gesammeltes Schreiben die Datei sichert
    pr.warten(0.5);
    let (gespeichert, fehler) = einstellungen::laden(&cfg);
    assert!(fehler.is_none(), "{fehler:?}");
    assert_eq!(gespeichert.schutz_grenze_db(), 15.0);
    drop(pr);

    // Neustart: gespeicherte +15 dBFS bleiben in App und Engine erhalten
    let tmp2 = tempfile::tempdir().unwrap();
    let mut pr = starten(tmp2.path());
    assert_eq!(pr.app().einstellungen().schutz_grenze_db(), 15.0);
    pr.bis(3.0, "Engine startet mit +15 dBFS", |a| (a.status().schutz_grenze_db - 15.0).abs() < 1e-6);

    // Doppelklick setzt zurück auf +18 dBFS Standard
    pr.taste(Key::Comma, STRG);
    pr.klick_auf("Audio");
    let feld = pr
        .h
        .query_all_by_label_contains("Ausgangsschutz +15")
        .last()
        .expect("Feld Ausgangsschutz +15 dBFS fehlt")
        .rect()
        .center();
    pr.doppelklick(feld);
    assert_eq!(pr.app().einstellungen().schutz_grenze_db(), 18.0);
    pr.bis(3.0, "Engine kehrt auf +18 dBFS zurück", |a| (a.status().schutz_grenze_db - 18.0).abs() < 1e-6);
}

#[test]
fn unbekannte_rechte_maustaste_verwirft_einstellungen_nicht() {
    let tmp = tempfile::tempdir().unwrap();
    let datei = tmp.path().join("einstellungen.json");
    std::fs::write(
        &datei,
        r#"{
            "kopfhoerer": false,
            "kopfhoerer_deckel_db": -9.0,
            "schutz_grenze_db": 12.0,
            "rechte_maustaste": "ZukuenftigesWerkzeug"
        }"#,
    )
    .unwrap();
    let (e, fehler) = einstellungen::laden(&datei);
    assert!(fehler.is_none(), "W13b: unbekannte rechte_maustaste darf Datei nicht verwerfen: {fehler:?}");
    assert!(!e.kopfhoerer);
    assert_eq!(e.kopfhoerer_deckel_db, -9.0);
    assert_eq!(e.schutz_grenze_db(), 12.0);
    assert_eq!(e.rechte_maustaste, None);
    assert!(!datei.with_extension("json.kaputt").exists());
}
