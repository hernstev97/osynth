//! Verfahren 10 (True Peak) und 11 (Lautheit), geprüft an Signalen mit bekannter Antwort, dazu
//! die Signalquellen (Sinus, Wechsel, Programm, WAV-Datei).
use osynth_messplatz::analyse;
use osynth_messplatz::aufnahme::{Plan, Quelle, Ziel};
use osynth_messplatz::ergebnis::{Ergebnis, Lautheit, Spitzen};
use osynth_messplatz::kandidat::{Kandidat, oeffnen};
use osynth_messplatz::messreihe::QuellAngabe;
use osynth_messplatz::messung::{self, Zusatz};
use osynth_messplatz::pruefreihe::faelle;
use osynth_messplatz::referenz::Referenz;
use osynth_messplatz::{db, soll};

const FS: u32 = 48_000;

fn referenz(r: &Referenz) -> Box<dyn Kandidat> {
    oeffnen(&format!("referenz:{}", serde_json::to_string(r).unwrap()), FS, 512).unwrap()
}

fn spitzen(geraet: Referenz, quelle: Quelle, deckel: Option<f64>) -> Spitzen {
    let a = messung::aufnehmen(referenz(&geraet).as_mut(), "spitzen", Plan::Spitzen { quelle, deckel_dbtp: deckel }, None).unwrap();
    match analyse::auswerten(&a).unwrap() {
        Ergebnis::Spitzen(s) => s,
        _ => panic!(),
    }
}

fn lautheit(geraet: Referenz, quelle: Quelle, ziel: Option<Ziel>) -> Lautheit {
    let a = messung::aufnehmen(referenz(&geraet).as_mut(), "lautheit", Plan::Lautheit { quelle, ziel }, None).unwrap();
    match analyse::auswerten(&a).unwrap() {
        Ergebnis::Lautheit(l) => l,
        _ => panic!(),
    }
}

/// Sinus bei fs/4 mit 45°: Die Samples liegen 3,01 dB unter der Amplitude, der True Peak ist
/// die Amplitude. Weitere Paare aus Frequenz und Phase genauso.
#[test]
fn sinus_zwischen_den_samples() {
    for (z, n, phase, sample_unter) in [(1usize, 4usize, 45.0, 3.0103), (1, 4, 0.0, 0.0), (1, 6, 60.0, 1.2494), (1, 8, 67.5, 0.6877)] {
        let s = spitzen(Referenz::Durch, faelle::quelle_sinus(FS, z, n, phase, 0.5, 0.2), Some(-3.0));
        let soll_db = db(0.5);
        assert!((s.aus_gesamt.sample_dbfs - (soll_db - sample_unter)).abs() < 1e-3, "fs·{z}/{n}, {phase}°: Sample-Spitze {}", s.aus_gesamt.sample_dbfs);
        assert!((s.aus_gesamt.genau_dbtp - soll_db).abs() < 1e-3, "fs·{z}/{n}, {phase}°: genau {}", s.aus_gesamt.genau_dbtp);
        // EBU Tech 3341: −6,0 +0,2 / −0,4 dBTP
        assert!((-6.4..=-5.8).contains(&s.aus_gesamt.true_peak_dbtp), "BS.1770: {}", s.aus_gesamt.true_peak_dbtp);
        let u = s.ueber.unwrap();
        assert_eq!(u.anzahl, 0);
        assert!(u.ueberschreitung_db < -2.5);
        assert_eq!(s.ein_gesamt, s.aus_gesamt);
    }
}

/// Folge +a, −a … mit Phasensprung: In der Mitte addieren sich alle Glieder der Interpolation.
#[test]
fn wechselfolge_hat_den_berechneten_hoechstwert() {
    let (halb, a) = (8, 0.25);
    let s = spitzen(Referenz::Durch, Quelle::Wechsel { vorlauf: 200, halb, amplitude: a, nachlauf: 200 }, Some(-12.0));
    let erwartet = soll::wechsel_spitze(halb, a);
    assert!((erwartet / a - 2.5744).abs() < 1e-3, "Faktor {}", erwartet / a);
    assert!((s.aus_gesamt.genau_dbtp - db(erwartet)).abs() < 1e-6, "{} gegen {}", s.aus_gesamt.genau_dbtp, db(erwartet));
    assert!((s.aus_gesamt.sample_dbfs - db(a)).abs() < 1e-9);
    // die Stelle liegt in der Mitte zwischen den beiden gleichen Samples
    assert!((s.aus[0].genau_lage_s * FS as f64 - (200.0 + 7.5)).abs() < 1e-3, "{}", s.aus[0].genau_lage_s * FS as f64);
    // Deckel −12 dBFS = Sample-Spitze: überschritten, eine Stelle je Kanal
    let u = s.ueber.unwrap();
    assert_eq!(u.anzahl, 2);
    assert!(u.ueberschreitung_genau_db > 8.0);
    assert_eq!((u.stellen[0].kanal, u.stellen[1].kanal), (0, 1));
}

/// Harter Clip: Die Sample-Spitze ist die Clip-Grenze, der wahre Höchstwert liegt darüber.
#[test]
fn clip_hat_spitzen_ueber_der_grenze() {
    let s = spitzen(Referenz::Clip { schwelle: 0.5 }, faelle::quelle_sinus(FS, 5, 32, 10.0, 1.0, 0.2), Some(-6.0));
    assert!((s.aus_gesamt.sample_dbfs - db(0.5)).abs() < 1e-9);
    assert!(s.aus_gesamt.genau_dbtp > db(0.5) + 0.5, "genau {}", s.aus_gesamt.genau_dbtp);
    assert!(s.aus_gesamt.genau_dbtp >= s.aus_gesamt.true_peak_dbtp - 0.05);
    assert!(s.ueber.unwrap().anzahl > 0);
    // Eingang unverzerrt: genauer Wert = Amplitude
    assert!(s.ein_gesamt.genau_dbtp.abs() < 1e-3);
}

/// EBU Tech 3341, Fall 1 und 2: 1 kHz stereo mit −23 bzw. −33 dBFS → M, S, I = −23 bzw. −33 LUFS.
#[test]
fn ebu_3341_fall_1_und_2() {
    for pegel in [-23.0, -33.0] {
        let l = lautheit(Referenz::Durch, faelle::quelle_ebu(FS, &[(pegel, 5.0)], 1), None);
        for w in [&l.ein, &l.aus] {
            assert!((w.integriert_lufs.unwrap() - pegel).abs() < 0.1, "I {:?}", w.integriert_lufs);
            assert!((w.momentan_max_lufs.unwrap() - pegel).abs() < 0.1);
            assert!((w.kurzzeit_max_lufs.unwrap() - pegel).abs() < 0.1);
            assert!((w.true_peak_dbtp - pegel).abs() < 0.05);
        }
        // gegen die Formel: Pegel plus Verstärkung der K-Bewertung bei 1 kHz
        let a = 10f64.powf(pegel / 20.0);
        assert!((l.aus.integriert_lufs.unwrap() - soll::lautheit_sinus(FS, 1000.0, a, a)).abs() < 1e-3);
    }
}

/// EBU Tech 3341, Fall 3 (verkürzt auf dieselben Verhältnisse): Das relative Tor lässt die
/// leisen Teile weg, I = −23 LUFS.
#[test]
fn relatives_tor() {
    let l = lautheit(Referenz::Durch, faelle::quelle_ebu(FS, &[(-36.0, 2.0), (-23.0, 12.0), (-36.0, 2.0)], 1), None);
    assert!((l.aus.integriert_lufs.unwrap() + 23.0).abs() < 0.1, "{:?}", l.aus.integriert_lufs);
    assert!(l.aus.bloecke_im_tor < l.aus.bloecke);
}

/// EBU Tech 3342, Fall 1 (verkürzt): zwei Töne 10 dB auseinander → LRA = 10 LU.
#[test]
fn ebu_3342_lautheitsbereich() {
    let l = lautheit(Referenz::Durch, faelle::quelle_ebu(FS, &[(-20.0, 10.0), (-30.0, 10.0)], 1), None);
    assert!((l.aus.lra_lu.unwrap() - 10.0).abs() < 1.0, "{:?}", l.aus.lra_lu);
}

/// Eine Verzögerung ändert nichts: Die Antwort wird um die gemeldete Latenz verschoben bewertet.
#[test]
fn latenz_wird_abgezogen() {
    let l = lautheit(Referenz::Verzoegerung { samples: 1000 }, faelle::quelle_ebu(FS, &[(-23.0, 4.0)], 1), None);
    assert_eq!(l.ein.integriert_lufs, l.aus.integriert_lufs);
    assert_eq!(l.verlauf.ein_momentan_lufs, l.verlauf.aus_momentan_lufs);
}

/// Urteil zum Lautheitsziel mit Abstand.
#[test]
fn lautheitsziel() {
    let quelle = faelle::quelle_ebu(FS, &[(-23.0, 4.0)], 1);
    let ja = lautheit(Referenz::Durch, quelle.clone(), Some(Ziel { lufs: -23.0, toleranz_lu: 0.5, deckel_dbtp: -1.0 }));
    assert!(ja.urteil.as_ref().unwrap().eingehalten);
    let nein = lautheit(Referenz::Durch, quelle.clone(), Some(Ziel { lufs: -14.0, toleranz_lu: 1.0, deckel_dbtp: -1.0 }));
    let u = nein.urteil.unwrap();
    assert!(!u.eingehalten && !u.lautheit_ok && u.true_peak_ok);
    assert!((u.lautheit_abstand_lu + 9.0).abs() < 0.1);
    // Deckel verletzt, Lautheit getroffen
    let spitze = lautheit(Referenz::Durch, quelle, Some(Ziel { lufs: -23.0, toleranz_lu: 0.5, deckel_dbtp: -30.0 }));
    let u = spitze.urteil.unwrap();
    assert!(!u.eingehalten && u.lautheit_ok && !u.true_peak_ok && u.true_peak_abstand_db > 6.9);
    // der Satz im Bericht nennt das Urteil
    let tafel = Ergebnis::Lautheit(nein_tafel()).tafel().unwrap();
    assert!(tafel.saetze.iter().any(|s| s.contains("nicht eingehalten")), "{:?}", tafel.saetze);
}

fn nein_tafel() -> Lautheit {
    lautheit(Referenz::Durch, faelle::quelle_ebu(FS, &[(-23.0, 4.0)], 1), Some(Ziel { lufs: -14.0, toleranz_lu: 1.0, deckel_dbtp: -1.0 }))
}

/// Das Programmsignal ist deterministisch, links und rechts verschieden, und wechselt in der Lautheit.
#[test]
fn programmsignal() {
    let quelle = Quelle::Programm { laenge: 16 * FS as usize, pegel_db: 0.0, saat: 1 };
    let a = osynth_messplatz::signal::quelle_erzeugen(&quelle, FS);
    let b = osynth_messplatz::signal::quelle_erzeugen(&quelle, FS);
    assert_eq!(a, b);
    assert_ne!(a.l, a.r);
    let l = lautheit(Referenz::Durch, quelle, None);
    assert!(l.ein.lra_lu.unwrap() > 3.0, "LRA {:?}", l.ein.lra_lu);
    let i = l.ein.integriert_lufs.unwrap();
    assert!((-30.0..=-8.0).contains(&i), "I {i}");
    // 6 dB leiser: 6 LU weniger
    let leiser = lautheit(Referenz::Durch, Quelle::Programm { laenge: 16 * FS as usize, pegel_db: -6.0, saat: 1 }, None);
    assert!((leiser.ein.integriert_lufs.unwrap() - (i - 6.0)).abs() < 1e-3);
}

/// WAV-Datei als Testsignal: Mono wird auf beide Kanäle gelegt, die Samples kommen unverändert an,
/// der Plan nennt Namen, Länge und SHA-256; eine falsche Abtastrate ist ein Fehler.
#[test]
fn wav_datei_als_testsignal() {
    let ordner = std::env::temp_dir().join(format!("osynth-messplatz-wav-{}", std::process::id()));
    std::fs::create_dir_all(&ordner).unwrap();
    let pfad = ordner.join("ton.wav");
    let spec = hound::WavSpec { channels: 1, sample_rate: FS, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(&pfad, spec).unwrap();
    let samples: Vec<i16> = (0..FS as usize).map(|n| (8192.0 * (2.0 * std::f64::consts::PI * 1000.0 * n as f64 / FS as f64).sin()).round() as i16).collect();
    for s in &samples {
        w.write_sample(*s).unwrap();
    }
    w.finalize().unwrap();

    let (quelle, signal) = QuellAngabe::Datei { pfad: pfad.clone() }.quelle(FS).unwrap();
    let Quelle::Datei { name, laenge, sha256 } = &quelle else { panic!() };
    assert_eq!((name.as_str(), *laenge, sha256.len()), ("ton.wav", FS as usize, 64));
    let signal = signal.unwrap();
    assert_eq!(signal.l, signal.r);
    assert_eq!(signal.l[12], samples[12] as f32 / 32768.0);
    let zusatz = Zusatz { stimulus: Some(signal.clone()), ..Default::default() };
    let a = messung::aufnehmen_mit(referenz(&Referenz::Durch).as_mut(), "datei", Plan::Lautheit { quelle: quelle.clone(), ziel: None }, None, &zusatz).unwrap();
    assert_eq!(a.stimulus.l, signal.l);
    let Ergebnis::Lautheit(l) = analyse::auswerten(&a).unwrap() else { panic!() };
    // 8192/32768 = −12,04 dBFS
    assert!((l.aus.integriert_lufs.unwrap() + 12.04).abs() < 0.05, "{:?}", l.aus.integriert_lufs);
    // ohne die Samples lässt sich der Plan nicht messen
    assert!(messung::aufnehmen(referenz(&Referenz::Durch).as_mut(), "datei", Plan::Lautheit { quelle, ziel: None }, None).unwrap_err().contains("Datei"));
    assert!(QuellAngabe::Datei { pfad }.quelle(44_100).unwrap_err().contains("48000 Hz"));
    std::fs::remove_dir_all(&ordner).unwrap();
}
