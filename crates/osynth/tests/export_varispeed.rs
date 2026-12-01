//! zt-o-06 (OSY-22, Teil von OSY-68): Der Export-Dialog nennt Varispeed. Ist Varispeed an,
//! steht dort „Varispeed +6 % wird mitgerechnet“ (in der Anzeige „Verstimmung“ in Halbtönen,
//! wie im Varispeed-Feld der Kopfzeile); ist es aus, steht nichts da. Echte App, Engine ohne
//! Audio-Gerät, simulierte Tastatur; exportiert wird hier nichts.
mod pruefhilfe;
use eframe::egui::{Key, Modifiers};
use egui_kittest::kittest::{NodeT, Queryable};
use osynth_modell::{Varispeed, VarispeedAnzeige, VarispeedModus};
use pruefhilfe::{Pr, STRG, sandkasten, starten};

/// Export-Dialog mit diesem Varispeed öffnen, die Hinweiszeile lesen, Dialog wieder schließen.
fn hinweis(pr: &mut Pr, v: Varispeed) -> Option<String> {
    pr.h.state_mut().einstellen(|p, _, _| p.varispeed = v);
    pr.schritte(3);
    pr.taste(Key::B, STRG);
    assert!(pr.gibt_es("Als WAV exportieren"), "Export-Dialog nicht offen");
    let zeile = pr.h.query_all_by_label_contains("wird mitgerechnet").next().map(|n| {
        // Text einer Beschriftung liegt bei AccessKit im Wert, nicht im Namen
        let k = n.accesskit_node();
        k.value().or_else(|| k.label()).unwrap_or_default()
    });
    pr.taste(Key::Escape, Modifiers::NONE);
    assert!(!pr.gibt_es("Als WAV exportieren"), "Export-Dialog nicht geschlossen");
    zeile
}

#[test]
fn export_dialog_nennt_varispeed() {
    sandkasten();
    let tmp = tempfile::tempdir().unwrap();
    let mut pr = starten(tmp.path());
    pr.spur("MIDI-Spur");
    let an = |prozent: f64, modus: VarispeedModus, anzeige: VarispeedAnzeige| Varispeed { an: true, modus, prozent, anzeige };

    // aus: keine Zeile
    assert_eq!(hinweis(&mut pr, Varispeed::default()), None, "Varispeed aus");
    // eingestellt, aber ausgeschaltet: keine Zeile
    assert_eq!(hinweis(&mut pr, Varispeed { an: false, ..an(6.0, VarispeedModus::NurGeschwindigkeit, VarispeedAnzeige::Prozent) }), None);
    // an, 0 %: es wird nichts verändert, keine Zeile
    assert_eq!(hinweis(&mut pr, an(0.0, VarispeedModus::Band, VarispeedAnzeige::Prozent)), None);

    // an: Prozent wie im Feld der Kopfzeile, ohne überflüssige Nullen
    assert_eq!(hinweis(&mut pr, an(6.0, VarispeedModus::NurGeschwindigkeit, VarispeedAnzeige::Prozent)).as_deref(), Some("Varispeed +6 % wird mitgerechnet"));
    // echtes Minuszeichen, deutsches Komma
    assert_eq!(hinweis(&mut pr, an(-12.5, VarispeedModus::Band, VarispeedAnzeige::Prozent)).as_deref(), Some("Varispeed −12,5 % wird mitgerechnet"));
    // Anzeige „Resultierendes Tempo“ hängt an der Abspielposition: im Dialog Prozent
    assert_eq!(hinweis(&mut pr, an(6.25, VarispeedModus::NurGeschwindigkeit, VarispeedAnzeige::Tempo)).as_deref(), Some("Varispeed +6,25 % wird mitgerechnet"));
    // Anzeige „Verstimmung“: Halbtöne wie im Feld (−5,6126 % sind ein Halbton tiefer)
    assert_eq!(hinweis(&mut pr, an(-5.6126, VarispeedModus::Band, VarispeedAnzeige::Verstimmung)).as_deref(), Some("Varispeed −1 HT wird mitgerechnet"));
    assert_eq!(hinweis(&mut pr, an(6.0, VarispeedModus::BandUndMidi, VarispeedAnzeige::Verstimmung)).as_deref(), Some("Varispeed +1,01 HT wird mitgerechnet"));
    let _ = pr.beenden();
}
