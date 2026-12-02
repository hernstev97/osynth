//! EQ-Angleich am echten Gerät: Rauschen läuft durch einen EQ mit bekannten Bändern; aus den
//! Langzeitspektren von Eingang und Ausgang findet der Angleich Bänder, die dieselbe Kurve
//! ergeben (Rauschen in den Spektren, wie in der Praxis).
mod eq_hilfe;
use eq_hilfe::*;
use osynth_geraete::eq::angleich::{self, GLAETTUNG_OKTAVEN, Kurve, Mittelspektrum, RASTER_PUNKTE, raster_frequenz};
use osynth_modell::EqTyp;

#[test]
fn baender_aus_den_spektren_von_rauschen_wiederfinden() {
    let fs = 48_000.0;
    let vorgabe = [band(EqTyp::TiefenRegal, 150.0, 5.0, 0.71, 12), band(EqTyp::Glocke, 700.0, -6.0, 2.0, 12), band(EqTyp::Glocke, 3000.0, 4.0, 1.2, 12), band(EqTyp::HoehenRegal, 8000.0, -4.0, 0.71, 12)];
    let (_g, mut inst) = instanz(&eq(&vorgabe), fs);
    // 30 s rosa Rauschen, wie Musik zu den Höhen hin leiser
    let ein = rosa(30 * 48_000, 0.8, 4711);
    let (mut l, mut r) = (ein.clone(), ein.clone());
    durchlauf(&mut inst, &mut l, &mut r, None, BLOCK);
    let mut vor = Mittelspektrum::neu(8192, fs);
    let mut nach = Mittelspektrum::neu(8192, fs);
    // in Häppchen, wie die Oberfläche sie aus dem Abgriff bekäme
    for (a, b) in ein.chunks(800).zip(l.chunks(800)) {
        vor.hinzufuegen(a);
        nach.hinzufuegen_stereo(b, b);
    }
    assert!(vor.dauer_s() > 29.0);
    let (differenz, ergebnis) = angleich::angleichen(&vor.kurve(GLAETTUNG_OKTAVEN), &nach.kurve(GLAETTUNG_OKTAVEN), 4);
    // die Differenz ist die Kurve des EQ (bis auf den Pegelunterschied und das Rauschen)
    let soll = Kurve::aus_baendern(&vorgabe);
    let mut gegen_soll = 0.0f64;
    let mut gegen_differenz = 0.0f64;
    let gefunden = Kurve::aus_baendern(&ergebnis.baender);
    for i in 0..RASTER_PUNKTE {
        let f = raster_frequenz(i);
        if (50.0..=16_000.0).contains(&f) {
            gegen_soll = gegen_soll.max((gefunden.db[i] - (soll.db[i] - differenz.versatz_db)).abs());
            gegen_differenz = gegen_differenz.max((gefunden.db[i] - differenz.kurve.db[i]).abs());
        }
    }
    eprintln!("Angleich aus Rauschen: {} Bänder, mittlerer Fehler {:.2} dB, größter Abstand zur wahren Kurve {gegen_soll:.2} dB, zur gemessenen Differenz {gegen_differenz:.2} dB, Pegelunterschied {:.2} dB", ergebnis.baender.len(), ergebnis.fehler_db, differenz.versatz_db);
    assert_eq!(ergebnis.baender.len(), 4);
    assert!(ergebnis.fehler_db < 0.4, "mittlerer Fehler {} dB", ergebnis.fehler_db);
    // der Pegelunterschied (Median der Kurve) kann von den Bändern nicht nachgebildet werden
    // und fehlt deshalb gleichmäßig; darüber hinaus höchstens 1 dB
    assert!(gegen_soll < 1.0, "Abstand zur wahren Kurve {gegen_soll} dB");
    assert!(differenz.gewicht.iter().all(|g| *g > 0.99), "Rauschen liegt überall weit über dem Boden");
    // mit mehr Bändern wird es nicht schlechter, mit einem deutlich
    let eins = angleich::baender_bestimmen(&differenz.kurve, Some(&differenz.gewicht), 1);
    let acht = angleich::baender_bestimmen(&differenz.kurve, Some(&differenz.gewicht), 8);
    assert!(eins.fehler_db > 2.0 * ergebnis.fehler_db && acht.fehler_db <= ergebnis.fehler_db * 1.05, "1: {} dB, 4: {} dB, 8: {} dB", eins.fehler_db, ergebnis.fehler_db, acht.fehler_db);
    // die vorgeschlagene Zahl für 0,5 dB Toleranz: höchstens vier
    let (anzahl, _) = angleich::anzahl_vorschlagen(&differenz.kurve, Some(&differenz.gewicht), 0.5, 24);
    assert!((2..=4).contains(&anzahl), "vorgeschlagen: {anzahl}");
}
