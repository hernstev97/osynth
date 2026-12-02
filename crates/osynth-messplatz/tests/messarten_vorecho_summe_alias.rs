//! Verfahren 9 (Vor- und Nachschwingen), 12 (Aliasing-Profil), 13 (Zweiton) und 14 (Summe der
//! Frequenzweichen), geprüft an Geräten mit bekannter Antwort.
use osynth_messplatz::analyse;
use osynth_messplatz::aufnahme::{Aufnahme, Plan};
use osynth_messplatz::ergebnis::{Ergebnis, Frequenzgang, Vorecho};
use osynth_messplatz::kandidat::{Kandidat, oeffnen};
use osynth_messplatz::messung::{self, Zusatz};
use osynth_messplatz::pruefreihe::{faelle, pruefen};
use osynth_messplatz::referenz::Referenz;
use osynth_messplatz::{DB_BODEN, db, soll};

const FS: u32 = 48_000;

fn referenz(r: &Referenz) -> Box<dyn Kandidat> {
    oeffnen(&format!("referenz:{}", serde_json::to_string(r).unwrap()), FS, 64).unwrap()
}

fn vorecho(geraet: Referenz, laenge: usize) -> Vorecho {
    let a = messung::aufnehmen(referenz(&geraet).as_mut(), "vorecho", Plan::Vorecho { vorlauf: 64, hoehe: 0.25, laenge }, Some(geraet)).unwrap();
    match analyse::auswerten(&a).unwrap() {
        Ergebnis::Vorecho(v) => v,
        _ => panic!(),
    }
}

/// Symmetrisches FIR: Spitze in der Mitte, Energie davor (E − h_mitte²)/2, Vor- und
/// Nachschwingen gleich lang, breitbandig und je Band.
#[test]
fn linearphasiges_fir() {
    let geraet = Referenz::LinFir { f0: 200.0, samples: 1500 };
    let v = vorecho(geraet.clone(), 24_000);
    assert_eq!((v.spitze, v.latenz_bezug), (1500, 1500));
    let (soll_vor, soll_dauer) = soll::vorecho_linfir(&geraet, FS, &v.schwellen_db).unwrap();
    assert!(soll_vor > -10.0 && soll_vor < -3.0, "fast die halbe Energie liegt vor der Spitze: {soll_vor}");
    assert!((v.breit.vor_energie_db - soll_vor).abs() < 1e-6);
    assert!((v.breit.nach_energie_db - soll_vor).abs() < 1e-6);
    assert!((v.vor_latenz_energie_db - soll_vor).abs() < 1e-6);
    for i in 0..3 {
        assert_eq!((v.breit.vor_s[i] * FS as f64).round() as usize, soll_dauer[i], "Schwelle {}", v.schwellen_db[i]);
        assert_eq!(v.breit.vor_s[i], v.breit.nach_s[i]);
    }
    // −100 dB reicht weiter zurück als −60 dB, höchstens bis zum Anfang des Filters
    assert!(v.breit.vor_s[2] >= v.breit.vor_s[0] && v.breit.vor_s[2] <= 1500.0 / FS as f64);
    // Bänder: das Vor-Echo sitzt bei den tiefen Frequenzen
    let band = |hz: f64| v.baender.iter().find(|b| b.mitte_hz == hz).unwrap_or_else(|| panic!("Band {hz} fehlt"));
    for hz in [63.0, 125.0, 250.0] {
        let b = band(hz);
        assert_eq!(b.spitze_versatz, 0, "Band {hz}");
        assert!((b.schwingen.vor_s[0] - b.schwingen.nach_s[0]).abs() <= 1.0 / FS as f64);
        assert!((b.schwingen.vor_energie_db - b.schwingen.nach_energie_db).abs() < 1e-6);
    }
    // im Durchlassbereich ist das Band so kurz wie sein Filter, an der Flanke klingt es länger vor
    assert!(band(250.0).schwingen.vor_s[0] > 1.5 * band(250.0).eigen_s[0], "Flanke: {:?} gegen {:?}", band(250.0).schwingen.vor_s, band(250.0).eigen_s);
    // weit im Sperrbereich steht nur Rundung: Das Band fehlt
    assert!(v.baender.iter().all(|b| b.mitte_hz < 8000.0));
    // Hüllkurve: höchstens 2048 Punkte, Zeit 0 an der Spitze, dort 0 dB
    assert!(v.huellkurve.zeit_s.len() <= 2048 && v.huellkurve.zeit_s.len() == v.huellkurve.pegel_db.len());
    assert!(v.huellkurve.pegel_db.iter().cloned().fold(f64::MIN, f64::max).abs() < 1e-12);
}

/// Minimalphasige Glocke und reine Verzögerung: kein Vor-Echo.
#[test]
fn ohne_vor_echo() {
    let g = vorecho(Referenz::Glocke { f0: 100.0, q: 4.0, gain_db: 12.0 }, 96_000);
    assert_eq!(g.spitze, 0);
    assert_eq!(g.breit.vor_energie_db, DB_BODEN);
    assert_eq!(g.vor_latenz_energie_db, DB_BODEN);
    assert!(g.breit.vor_s.iter().all(|s| *s == 0.0));
    assert!(g.breit.nach_s[0] > 0.01, "die Glocke klingt nach: {:?}", g.breit.nach_s);
    // die schmale Glocke klingt leise, aber lange nach
    assert!(g.breit.nach_energie_db > -60.0 && g.breit.nach_energie_db < 0.0, "{}", g.breit.nach_energie_db);

    let d = vorecho(Referenz::Verzoegerung { samples: 1000 }, 24_000);
    assert_eq!((d.spitze, d.latenz_bezug), (1000, 1000));
    assert_eq!((d.breit.vor_energie_db, d.breit.nach_energie_db), (DB_BODEN, DB_BODEN));
    assert!(d.breit.vor_s.iter().chain(&d.breit.nach_s).all(|s| *s == 0.0));
    // je Band zeigt die Verzögerung genau das Bandfilter selbst
    assert!(!d.baender.is_empty());
    for b in &d.baender {
        assert_eq!(b.spitze_versatz, 0);
        for i in 0..3 {
            assert!((b.schwingen.vor_s[i] - b.eigen_s[i]).abs() <= 1.0 / FS as f64, "Band {}: {:?} gegen {:?}", b.mitte_hz, b.schwingen.vor_s, b.eigen_s);
        }
        assert!(b.schwingen.vor_energie_db < -60.0);
    }
}

/// Ein minimalphasiger Tiefpass hat Energie vor seiner Spitze (der Anstieg), aber keine vor der
/// gemeldeten Latenz.
#[test]
fn tiefpass_steigt_vor_der_spitze_an() {
    let v = vorecho(Referenz::Tiefpass { f0: 100.0, ordnung: 4 }, 48_000);
    assert!(v.spitze > 50);
    assert!(v.breit.vor_energie_db > -20.0);
    assert_eq!(v.vor_latenz_energie_db, DB_BODEN);
}

fn impuls(geraet: &Referenz, neutral: bool) -> Aufnahme {
    messung::aufnehmen_mit(referenz(geraet).as_mut(), "weiche", faelle::plan_impuls(FS), Some(geraet.clone()), &Zusatz { neutral, ..Default::default() }).unwrap()
}

fn frequenzgang(a: &Aufnahme) -> Frequenzgang {
    match analyse::auswerten(a).unwrap() {
        Ergebnis::Frequenzgang(f) => f,
        _ => panic!(),
    }
}

/// Summe der Teile: Tief- und Hochpass einzeln gemessen und addiert.
fn summe(typ: u32, hoch: u32) -> Frequenzgang {
    let f0 = faelle::weichen_f0(FS);
    let teile = [impuls(&Referenz::Weiche { f0, typ, zweig: 0 }, false), impuls(&Referenz::Weiche { f0, typ, zweig: hoch }, false)];
    let s = messung::summieren("summe", &teile.iter().collect::<Vec<_>>()).unwrap();
    assert!(s.fall.neutral);
    assert_eq!(s.fall.teile, ["weiche", "weiche"]);
    frequenzgang(&s)
}

/// Linkwitz-Riley 4. Ordnung: Die Summe ist ein Allpass, Betrag exakt 1; die Phase ist die des
/// Allpasses und weicht von der reinen Verzögerung ab.
#[test]
fn linkwitz_riley_4_summiert_zu_einem_allpass() {
    let f0 = faelle::weichen_f0(FS);
    let n = summe(2, 1).neutral.unwrap();
    assert!(n.betrag_max_db < 1e-5, "Betrag weicht um {} dB ab", n.betrag_max_db);
    assert!(n.phase_max_grad > 170.0, "Allpass dreht die Phase: {}", n.phase_max_grad);
    // dasselbe als ein Gerät gemessen
    let ganz = frequenzgang(&impuls(&Referenz::Weiche { f0, typ: 2, zweig: 3 }, true)).neutral.unwrap();
    assert!((ganz.betrag_max_db - n.betrag_max_db).abs() < 1e-5);
    assert!((ganz.phase_max_grad - n.phase_max_grad).abs() < 1e-3);
    // ohne die Angabe „neutral“ gibt es die Kennzahlen nicht (alte Ergebnisse bleiben, wie sie sind)
    assert!(frequenzgang(&impuls(&Referenz::Weiche { f0, typ: 2, zweig: 3 }, false)).neutral.is_none());
}

/// Linkwitz-Riley 2. Ordnung ohne Polaritätsdreh: Kerbe bei fc. Mit Dreh: Allpass.
#[test]
fn linkwitz_riley_2_kerbe_und_allpass() {
    let f0 = faelle::weichen_f0(FS);
    let kerbe = summe(1, 1).neutral.unwrap();
    assert!(kerbe.betrag_max_db > 100.0, "Kerbe nur {} dB tief", kerbe.betrag_max_db);
    assert!((kerbe.betrag_bei_hz / f0 - 1.0).abs() < 1e-9);
    let gedreht = summe(1, 2).neutral.unwrap();
    assert!(gedreht.betrag_max_db < 1e-5);
}

/// Butterworth 2. Ordnung: mit gedrehtem Hochpass +3,01 dB bei fc.
#[test]
fn butterworth_2_ueberhoeht_um_3_db() {
    let f0 = faelle::weichen_f0(FS);
    let n = summe(0, 2).neutral.unwrap();
    assert!((n.betrag_max_db - 20.0 * 2f64.sqrt().log10()).abs() < 1e-5, "{}", n.betrag_max_db);
    assert!((n.betrag_bei_hz / f0 - 1.0).abs() < 1e-9);
}

/// Die Summe verlangt gleiche Pläne und einen Frequenzgang.
#[test]
fn summe_prueft_ihre_teile() {
    let a = impuls(&Referenz::Durch, false);
    let anderer = messung::aufnehmen(referenz(&Referenz::Durch).as_mut(), "x", Plan::Impuls { vorlauf: 64, hoehe: 0.5, laenge: 96_000 }, None).unwrap();
    assert!(messung::summieren("s", &[&a, &anderer]).unwrap_err().contains("verschiedenem Testsignal"));
    assert!(messung::summieren("s", &[]).is_err());
    let ton = messung::aufnehmen(referenz(&Referenz::Durch).as_mut(), "t", faelle::plan_ton(FS, &[(1000.0, 0.5)]), None).unwrap();
    assert!(messung::summieren("s", &[&ton]).unwrap_err().contains("Frequenzgänge"));
    // verschiedene Latenzen: es gilt die größte, die kürzere Aufnahme wird aufgefüllt
    let spaet = impuls(&Referenz::Verzoegerung { samples: 10 }, false);
    let s = messung::summieren("s", &[&a, &spaet]).unwrap();
    assert_eq!(s.fall.latenz_gemeldet, 10);
    assert_eq!((s.antwort.l[64], s.antwort.l[74]), (0.25, 0.25));
}

/// Aliasing-Profil: Alias-Summe und stärkste Alias-Linie je Ton gegen die Fourier-Koeffizienten
/// der Kennlinie.
#[test]
fn aliasprofil_gegen_formel() {
    let geraet = Referenz::Kubik;
    let plan = faelle::plan_aliasprofil(FS, 4096, &faelle::alias_frequenzen(FS), &[-12.0, 0.0]);
    let Plan::Aliasprofil { fenster, segmente } = plan.clone() else { panic!() };
    let a = messung::aufnehmen(referenz(&geraet).as_mut(), "alias", plan, Some(geraet.clone())).unwrap();
    let Ergebnis::Aliasprofil(p) = analyse::auswerten(&a).unwrap() else { panic!() };
    assert_eq!(p.pegel.len(), 2);
    assert!((p.pegel[0].pegel_ein_dbfs + 12.0).abs() < 1e-9 && p.pegel[1].pegel_ein_dbfs.abs() < 1e-9);
    let je = segmente.len() / 2;
    assert_eq!(p.pegel[1].frequenz_hz.len(), je);
    assert!(p.pegel[1].frequenz_hz.windows(2).all(|w| w[0] < w[1]) && *p.pegel[1].frequenz_hz.last().unwrap() > 0.48 * FS as f64);
    let mut mit_alias = 0;
    for (i, seg) in segmente[je..].iter().enumerate() {
        let s = pruefen::ton_soll(&geraet, seg.amplitude, seg.bin, fenster).unwrap();
        if s.alias_db > -100.0 {
            mit_alias += 1;
            assert!((p.pegel[1].alias_db[i] - s.alias_db).abs() < 1e-3, "Ton {i}: {} gegen {}", p.pegel[1].alias_db[i], s.alias_db);
            // Kubik: der einzige Alias-Anteil ist der dritte Oberton, a³/12 gegen a − a³/4
            assert!((p.pegel[1].staerkste_dbc[i] - db((1.0 / 12.0) / 0.75)).abs() < 1e-3);
            assert!(p.pegel[1].staerkste_hz[i] > 0.0 && p.pegel[1].staerkste_hz[i] < FS as f64 / 2.0);
        } else {
            assert!(p.pegel[1].alias_db[i] < -100.0);
        }
    }
    // der dritte Oberton faltet ab fs/6
    assert!(mit_alias >= 5, "nur {mit_alias} Töne mit Aliasing");
}

/// Zweiton 18 + 19 kHz durch x − x³/3: Produkte dritter Ordnung, die über fs/2 liegen, falten
/// zurück; ihre Pegel stehen in der Formel.
#[test]
fn zweiton_gegen_formel() {
    let plan = faelle::plan_zweiton(FS, 16_384, 18_000.0, 19_000.0, 0.5, 0.5);
    let Plan::Zweiton { fenster, bin_a, bin_b, .. } = plan else { panic!() };
    let a = messung::aufnehmen(referenz(&Referenz::Kubik).as_mut(), "zweiton", plan.clone(), None).unwrap();
    let Ergebnis::Zweiton(z) = analyse::auswerten(&a).unwrap() else { panic!() };
    let s = soll::spektrum_zweiton_kubik(0.5, 0.5, bin_a, bin_b, fenster);
    assert!((z.ton_a_dbfs - db(s[bin_a])).abs() < 1e-5 && (z.ton_b_dbfs - db(s[bin_b])).abs() < 1e-5);
    // Töne: a − a³/4 − ab²/2 = 0,5 − 0,03125 − 0,0625
    assert!((s[bin_a] - 0.40625).abs() < 1e-12);
    // 2f_A − f_B = 17 kHz und 2f_B − f_A = 20 kHz liegen unter fs/2: a²b/4 = 0,03125
    assert!((z.imd3_dbc - db(0.03125 / 0.40625)).abs() < 1e-4, "{}", z.imd3_dbc);
    // 3f_A = 54 kHz → 6 kHz, 2f_A + f_B = 55 → 7, 2f_B + f_A = 56 → 8, 3f_B = 57 → 9 kHz
    let gefaltet: Vec<f64> = z.produkte.iter().filter(|p| p.gefaltet).map(|p| (p.frequenz_hz / 1000.0).round()).collect();
    for khz in [6.0, 7.0, 8.0, 9.0] {
        assert!(gefaltet.contains(&khz), "{khz} kHz fehlt in {gefaltet:?}");
    }
    let soll_falt = (2.0 * (0.125f64 / 12.0).powi(2) + 2.0 * 0.03125f64.powi(2)).sqrt();
    assert!((z.falt_summe_dbc - db(soll_falt / 0.40625)).abs() < 1e-4, "{}", z.falt_summe_dbc);
    // eine kubische Kennlinie macht keinen Differenzton
    assert!(z.differenz_dbc < -140.0 && z.rest_dbc < -130.0, "{} / {}", z.differenz_dbc, z.rest_dbc);
    // Durchleitung: gar keine Produkte
    let a = messung::aufnehmen(referenz(&Referenz::Durch).as_mut(), "zweiton", plan, None).unwrap();
    let Ergebnis::Zweiton(d) = analyse::auswerten(&a).unwrap() else { panic!() };
    assert!(d.falt_summe_dbc < -140.0 && d.produkt_summe_dbc < -140.0 && d.produkte.is_empty());
}
