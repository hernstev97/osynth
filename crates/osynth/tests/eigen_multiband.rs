//! Multiband-Dynamik (OSY-61) durch das echte Programm im Sandkasten: einfügen, Fenster öffnen,
//! Bänder anlegen und bedienen, Rückgängig, Sichern, Beenden und Wieder-Öffnen, Export.
//! Nichts ist hörbar, nichts berührt das echte Zuhause.
mod pruefhilfe;

use eframe::egui::{Key, Modifiers};
use osynth_modell::{DynQuelle, EigenArt, EigenGeraet, MbArt, MbEinstellung, MbModus, MbUeberabtastung};
use pruefhilfe::*;

fn lesen(pr: &Pr) -> MbEinstellung {
    match pr.projekt().master.geraete.iter().find_map(|g| g.eigen.clone()) {
        Some(EigenGeraet::Multiband(m)) => m,
        anderes => panic!("erwartete die Multiband-Dynamik auf dem Master, fand {anderes:?}"),
    }
}

#[test]
fn osy61_multiband_einfuegen_bedienen_undo_sichern_und_wieder_oeffnen() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut pr = starten(tmp.path());

    // das Gerät steht in der Plugin-Liste wie die anderen eigenen Geräte
    let infos = osynth::eigen::plugin_infos();
    assert!(infos.iter().any(|i| i.name == osynth_modell::MB_NAME && i.plugin_id == osynth_modell::MULTIBAND_KENNUNG), "fehlt in der Plugin-Liste");

    // auf den Master legen und das Fenster öffnen
    let mut id = String::new();
    pr.h.state_mut().einstellen(|p, _, _| id = p.master.eigenes_geraet_hinzufuegen(EigenArt::Multiband).id.clone());
    pr.schritte(3);
    osynth::eigen::oeffnen(&pr.h.ctx, &id);
    pr.schritte(4);
    assert!(osynth::eigen::ist_offen(&pr.h.ctx, &id));
    assert!(lesen(&pr).baender.is_empty());

    // zwei Bänder anlegen: das erste nimmt das ganze Spektrum, das zweite die Werkseinstellung
    pr.klick_auf("Band hinzufügen");
    pr.schritte(2);
    pr.klick_auf("Band hinzufügen");
    pr.schritte(2);
    let m = lesen(&pr);
    assert_eq!(m.baender.len(), 2);
    assert_eq!((m.baender[0].von_hz, m.baender[0].bis_hz), (30.0, 30_000.0));
    assert_eq!(m.baender[1].bereich_db, 0.0, "ein neues Band ist neutral");

    // das zweite Band ist gewählt: Art, Quelle, Solo, Stumm
    pr.klick_auf("Band 2 Art: Expansion");
    pr.klick_auf("Band 2 Quelle: Sidechain");
    pr.klick_auf("Band 2 Solo");
    pr.klick_auf("Band 2 Stumm");
    pr.schritte(2);
    let b = lesen(&pr).baender[1].clone();
    assert!(b.art == MbArt::Expansion && b.quelle == DynQuelle::Sidechain && b.solo && b.stumm && b.an);
    assert!(pr.gibt_es("Band 2 Schwelle") && pr.gibt_es("Band 2 Bereich") && pr.gibt_es("Band 2 Ratio") && pr.gibt_es("Band 2 Lookahead"));

    // Band 1 wählen und abschalten
    pr.klick_auf("Band 1 wählen");
    pr.schritte(2);
    pr.klick_auf("Band 1 an");
    pr.schritte(2);
    assert!(!lesen(&pr).baender[0].an);

    // Modus, Überabtastung, Lookahead
    pr.klick_auf("Modus: Linear");
    pr.klick_auf("Überabtastung: 4×");
    pr.klick_auf("Lookahead für alle Bänder");
    pr.schritte(3);
    let m = lesen(&pr);
    assert!(m.modus == MbModus::Linear && m.ueberabtastung == MbUeberabtastung::X4 && !m.lookahead_an);
    // die Engine hat mit der neuen Latenz gebaut und das Gerät rechnet weiter
    pr.schritte(6);

    // Strg+Z nimmt den Lookahead-Schalter zurück, Strg+Umschalt+Z stellt ihn wieder her
    pr.taste(Key::Z, STRG);
    pr.schritte(2);
    assert!(lesen(&pr).lookahead_an);
    pr.taste(Key::Z, Modifiers { ctrl: true, shift: true, command: true, ..Default::default() });
    pr.schritte(2);
    assert!(!lesen(&pr).lookahead_an);

    // ein Band löschen und zurückholen
    pr.klick_auf("Band 1 löschen");
    pr.schritte(2);
    assert_eq!(lesen(&pr).baender.len(), 1);
    pr.taste(Key::Z, STRG);
    pr.schritte(2);
    assert_eq!(lesen(&pr).baender.len(), 2);

    // Export läuft mit dem Gerät (leeres Projekt: Stille, aber endliche Werte und kein Fehler)
    let v = pr.export("mit-multiband.wav", 0.0, 2.0);
    assert!(!v.is_empty() && v.iter().all(|x| x.is_finite()));

    // Sichern, beenden, wieder öffnen: alles ist da
    let vorher = lesen(&pr);
    pr.sichern();
    let wurzel = pr.beenden();
    let neu = osynth::sitzung::Sitzung::oeffnen(&wurzel.join("Projekt")).unwrap();
    let nach = neu.projekt.master.geraete.iter().find_map(|g| g.eigen.clone());
    assert_eq!(nach, Some(EigenGeraet::Multiband(vorher)));
}
