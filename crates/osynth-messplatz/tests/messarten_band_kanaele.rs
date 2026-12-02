//! Verfahren 8 (Zeitverhalten eines dynamischen Bands, auch mit Auslöser an der Sidechain) und
//! Kanal-Wege (links, rechts, Mitte, Seite), geprüft an Geräten mit bekannter Antwort.
use osynth_messplatz::analyse;
use osynth_messplatz::aufnahme::{Ausgaenge, Ausloeser, AusloeserKanal, AusloeserZiel, Eingang, Kanaele, Plan};
use osynth_messplatz::ergebnis::{Ergebnis, Zeitverhalten};
use osynth_messplatz::kandidat::{FnKandidat, Kandidat, oeffnen};
use osynth_messplatz::messung::{self, Zusatz};
use osynth_messplatz::pruefreihe::faelle;
use osynth_messplatz::referenz::Referenz;

const FS: u32 = 48_000;

fn referenz(r: &Referenz) -> Box<dyn Kandidat> {
    oeffnen(&format!("referenz:{}", serde_json::to_string(r).unwrap()), FS, 333).unwrap()
}

fn zeit(e: Ergebnis) -> Zeitverhalten {
    match e {
        Ergebnis::Zeitverhalten(z) => z,
        anderes => panic!("erwartet Zeitverhalten, ist {}", anderes.art()),
    }
}

/// Auslöser an der Sidechain, gleiche Frequenz wie der Messton: t63 = Zeitkonstante, Endwert aus
/// der Kennlinie.
#[test]
fn ausloeser_an_der_sidechain() {
    let p = 48;
    let geraet = faelle::bandkompressor(0.01, 0.1, p, 0, true);
    let plan = faelle::plan_band(FS, p, 0.1, Ausloeser { periode: p, ziel: AusloeserZiel::Sidechain, kanal: AusloeserKanal::Beide }, None, &[-50.0, -10.0, -50.0], &[0.2, 0.3, 2.0]);
    let a = messung::aufnehmen(referenz(&geraet).as_mut(), "band", plan, Some(geraet)).unwrap();
    // Hauptsignal ist nur der Messton
    let spitze = a.stimulus.l.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!((spitze - 0.1).abs() < 1e-6);
    let z = zeit(analyse::auswerten(&a).unwrap());
    assert_eq!(z.verfahren, "demodulation");
    assert_eq!(z.spruenge.len(), 2);
    let (hoch, runter) = (&z.spruenge[0], &z.spruenge[1]);
    // Schwelle −30, Ratio 4: bei −10 dBFS am Auslöser 15 dB Minderung, bei −50 keine
    assert!((hoch.g_start_db).abs() < 1e-6 && (hoch.g_ende_db + 15.0).abs() < 1e-6, "{hoch:?}");
    assert!((runter.g_ende_db).abs() < 1e-6, "{runter:?}");
    assert!((hoch.tau_s.unwrap() / 0.01 - 1.0).abs() < 2e-3, "Attack {:?}", hoch.tau_s);
    assert!((runter.tau_s.unwrap() / 0.1 - 1.0).abs() < 2e-3, "Release {:?}", runter.tau_s);
    // Totzeit: Viertelperiode des Detektors plus halbes Fenster
    let totzeit = (12.0 + 24.0 + 2.0) / FS as f64;
    assert!((hoch.t63_s.unwrap() - 0.01).abs() < totzeit + 1e-4, "t63 {:?}", hoch.t63_s);
    assert!((runter.t63_s.unwrap() - 0.1).abs() < totzeit + 1e-3, "t63 {:?}", runter.t63_s);
    assert!(z.streuung_db < 1e-6);
}

/// Auslöser mit anderer Frequenz im Hauptsignal: Das Fenster über beide Perioden löscht ihn.
#[test]
fn ausloeser_im_hauptsignal() {
    let p = 48;
    let geraet = faelle::bandkompressor(0.05, 0.2, 4 * p, p, false);
    let plan = faelle::plan_band(FS, p, 0.5, Ausloeser { periode: 4 * p, ziel: AusloeserZiel::Haupt, kanal: AusloeserKanal::Beide }, None, &[-50.0, -16.0, -50.0], &[2.0, 1.0, 3.0]);
    // Der erste Abschnitt ist lang: Bis das Kammfilter des Geräts gefüllt ist (eine Periode des
    // Messtons), sieht sein Detektor den Messton und regelt kurz; das muss erst abklingen.
    let Plan::Band { fenster, .. } = &plan else { panic!() };
    assert_eq!(*fenster, 4 * p, "Fenster = kleinstes gemeinsames Vielfaches der Perioden");
    let a = messung::aufnehmen(referenz(&geraet).as_mut(), "band", plan, Some(geraet)).unwrap();
    let z = zeit(analyse::auswerten(&a).unwrap());
    // −16 dBFS: 14 dB über der Schwelle, Ratio 4 → 10,5 dB Minderung
    assert!((z.spruenge[0].g_ende_db + 10.5).abs() < 1e-5, "{:?}", z.spruenge[0]);
    assert!((z.spruenge[0].tau_s.unwrap() / 0.05 - 1.0).abs() < 5e-3, "Attack {:?}", z.spruenge[0]);
    assert!((z.spruenge[1].tau_s.unwrap() / 0.2 - 1.0).abs() < 5e-3, "Release {:?}", z.spruenge[1]);
    assert!(z.streuung_db < 1e-3, "eingeschwungen: {}", z.streuung_db);
}

/// f_mess = f_auslöser ohne eigenen Messton: ein Ton bei 50 Hz, der springt.
#[test]
fn ein_ton_bei_50_hz_springt() {
    let p = 960;
    let geraet = faelle::bandkompressor(0.1, 0.5, p, 0, false);
    let plan = faelle::plan_band(FS, p, 0.0, Ausloeser { periode: p, ziel: AusloeserZiel::Haupt, kanal: AusloeserKanal::Beide }, None, &[-40.0, -6.0, -40.0], &[0.5, 2.0, 8.0]);
    let a = messung::aufnehmen(referenz(&geraet).as_mut(), "band", plan, Some(geraet)).unwrap();
    let z = zeit(analyse::auswerten(&a).unwrap());
    assert!((z.frequenz_hz - 50.0).abs() < 1e-9);
    assert!((z.spruenge[0].von_dbfs + 40.0).abs() < 1e-9 && (z.spruenge[0].nach_dbfs + 6.0).abs() < 1e-9);
    assert!((z.spruenge[0].g_ende_db + 18.0).abs() < 1e-5, "{:?}", z.spruenge[0]);
    assert!((z.spruenge[0].tau_s.unwrap() / 0.1 - 1.0).abs() < 5e-3);
    assert!((z.spruenge[1].tau_s.unwrap() / 0.5 - 1.0).abs() < 5e-3);
    // saubere Hüllkurve: am Ende der Abschnitte keine Welligkeit
    assert!(z.streuung_db < 1e-4, "{}", z.streuung_db);
}

/// Ein Kandidat ohne Neben-Eingang lehnt einen Plan mit Auslöser an der Sidechain ab.
#[test]
fn ohne_sidechain_eingang_ist_es_ein_fehler() {
    let plan = faelle::plan_band(FS, 48, 0.1, Ausloeser { periode: 48, ziel: AusloeserZiel::Sidechain, kanal: AusloeserKanal::Beide }, None, &[-50.0, -10.0], &[0.1, 0.1]);
    let mut k = FnKandidat::neu(FS, 512, 0, Box::new(|| |_: &mut [f32], _: &mut [f32]| {}));
    let e = messung::aufnehmen(&mut k, "band", plan, None).unwrap_err();
    assert!(e.contains("Sidechain"), "{e}");
}

/// Ungültige Pläne nennen den Verstoß.
#[test]
fn plan_band_wird_geprueft() {
    use osynth_messplatz::aufnahme::Abschnitt;
    use osynth_messplatz::signal::pruefen;
    let ausloeser = |periode, ziel| Ausloeser { periode, ziel, kanal: AusloeserKanal::Beide };
    let plan = |fenster, periode_a, ziel, amplitude| Plan::Band { periode: 48, amplitude, ausloeser: ausloeser(periode_a, ziel), fenster, abschnitte: vec![Abschnitt { start: 0, laenge: 960, amplitude: 0.1 }, Abschnitt { start: 960, laenge: 960, amplitude: 0.5 }] };
    assert!(pruefen(&plan(192, 192, AusloeserZiel::Haupt, 0.1)).is_ok());
    assert!(pruefen(&plan(48, 192, AusloeserZiel::Haupt, 0.1)).unwrap_err().contains("beider Perioden"));
    assert!(pruefen(&plan(48, 192, AusloeserZiel::Sidechain, 0.1)).is_ok());
    assert!(pruefen(&plan(50, 48, AusloeserZiel::Sidechain, 0.1)).unwrap_err().contains("halben Periode"));
    assert!(pruefen(&plan(48, 192, AusloeserZiel::Sidechain, 0.0)).unwrap_err().contains("ohne Messton"));
    assert!(pruefen(&plan(48, 48, AusloeserZiel::Haupt, 0.0)).is_ok());
}

fn glocke() -> Referenz {
    Referenz::Glocke { f0: 1000.0, q: 1.0, gain_db: 6.0 }
}

fn frequenzgang_bei_1k(e: &Ergebnis) -> f64 {
    let Ergebnis::Frequenzgang(f) = e else { panic!("kein Frequenzgang") };
    let i = (0..f.frequenz_hz.len()).min_by(|a, b| (f.frequenz_hz[*a] - 1000.0).abs().total_cmp(&(f.frequenz_hz[*b] - 1000.0).abs())).unwrap();
    f.betrag_db[i]
}

/// Testsignal nur links: Der linke Ausgang zeigt das Gerät, der rechte ist still.
#[test]
fn kanal_links_und_rechts() {
    for (ein, aktiv) in [(Eingang::Links, 0), (Eingang::Rechts, 1)] {
        let zusatz = Zusatz { kanaele: Some(Kanaele { ein, aus: Ausgaenge::Lr }), ..Default::default() };
        let a = messung::aufnehmen_mit(referenz(&glocke()).as_mut(), "kanal", faelle::plan_impuls(FS), None, &zusatz).unwrap();
        let still = if aktiv == 0 { &a.stimulus.r } else { &a.stimulus.l };
        assert!(still.iter().all(|v| *v == 0.0), "der andere Kanal des Testsignals ist still");
        let erste = analyse::auswerten(&a).unwrap();
        let (name, zweite) = analyse::auswerten_zweit(&a).unwrap().unwrap();
        assert_eq!(name, "rechts");
        let (an, aus) = if aktiv == 0 { (&erste, &zweite) } else { (&zweite, &erste) };
        assert!((frequenzgang_bei_1k(an) - 6.0).abs() < 0.01, "{}", frequenzgang_bei_1k(an));
        assert_eq!(frequenzgang_bei_1k(aus), -400.0);
    }
}

/// Mitte und Seite: Das Prüfgerät rechnet beide Kanäle gleich, also bleibt Mitte Mitte und
/// Seite Seite; der jeweils andere Ausgang ist exakt still.
#[test]
fn kanal_mitte_und_seite() {
    for (ein, aktiv) in [(Eingang::Mitte, 0), (Eingang::Seite, 1)] {
        let zusatz = Zusatz { kanaele: Some(Kanaele { ein, aus: Ausgaenge::Ms }), ..Default::default() };
        let a = messung::aufnehmen_mit(referenz(&glocke()).as_mut(), "kanal", faelle::plan_impuls(FS), None, &zusatz).unwrap();
        if ein == Eingang::Seite {
            assert!(a.stimulus.l.iter().zip(&a.stimulus.r).all(|(l, r)| *l == -*r));
        }
        let erste = analyse::auswerten(&a).unwrap();
        let (name, zweite) = analyse::auswerten_zweit(&a).unwrap().unwrap();
        assert_eq!(name, "seite");
        let (an, aus) = if aktiv == 0 { (&erste, &zweite) } else { (&zweite, &erste) };
        assert!((frequenzgang_bei_1k(an) - 6.0).abs() < 0.01);
        assert_eq!(frequenzgang_bei_1k(aus), -400.0);
    }
}

/// Ohne Kanal-Weg gibt es kein zweites Ergebnis, und das erste ist das des linken Kanals.
#[test]
fn vorgabe_bleibt_links() {
    let a = messung::aufnehmen(referenz(&glocke()).as_mut(), "kanal", faelle::plan_impuls(FS), None).unwrap();
    assert!(a.fall.kanaele.is_none());
    assert!(analyse::auswerten_zweit(&a).unwrap().is_none());
    assert_eq!(a.stimulus.l, a.stimulus.r);
    // fall.json ohne Kanal-Weg hat die neuen Felder nicht
    let text = serde_json::to_string(&a.fall).unwrap();
    for feld in ["kanaele", "ausgang", "neutral", "teile"] {
        assert!(!text.contains(feld), "{feld} steht in {text}");
    }
}

/// Auslöser nur links: Der rechte Kanal eines Geräts, das je Kanal regelt, bleibt bei 0 dB.
#[test]
fn ausloeser_nur_links_kanal_kopplung() {
    let p = 48;
    let geraet = faelle::bandkompressor(0.01, 0.1, p, 0, true);
    let plan = faelle::plan_band(FS, p, 0.1, Ausloeser { periode: p, ziel: AusloeserZiel::Sidechain, kanal: AusloeserKanal::Links }, None, &[-50.0, -10.0, -50.0], &[0.2, 0.3, 1.0]);
    let zusatz = Zusatz { kanaele: Some(Kanaele { ein: Eingang::Mitte, aus: Ausgaenge::Lr }), ..Default::default() };
    let a = messung::aufnehmen_mit(referenz(&geraet).as_mut(), "kopplung", plan, None, &zusatz).unwrap();
    let links = zeit(analyse::auswerten(&a).unwrap());
    let rechts = zeit(analyse::auswerten_zweit(&a).unwrap().unwrap().1);
    assert!((links.spruenge[0].g_ende_db + 15.0).abs() < 1e-6);
    assert!(rechts.spruenge.iter().all(|s| s.g_ende_db.abs() < 1e-6 && s.t63_s.is_none()), "{:?}", rechts.spruenge);
}
