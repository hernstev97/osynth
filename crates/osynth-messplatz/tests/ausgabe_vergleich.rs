//! Paket Ausgabe: Vergleich zweier Ergebnisse (Verfahren 7, Toleranzen Abschnitt 8).
#[path = "ausgabe_muster/mod.rs"]
mod muster;

use muster::{KOMPRESSOR, Kompressor, kandidat, messdatei};
use osynth_messplatz::ausgabe;
use osynth_messplatz::ergebnis::{Ergebnis, Kennzahl, Messdatei, Vergleich};
use std::path::{Path, PathBuf};

const LAENGE: usize = 8192 - 64;

fn ordner(name: &str) -> PathBuf {
    let p = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ausgabe_vergleich").join(name);
    let _ = std::fs::remove_dir_all(&p);
    p
}

fn zahl<'a>(v: &'a Vergleich, name: &str) -> &'a Kennzahl {
    v.kennzahlen
        .iter()
        .find(|k| k.name == name)
        .unwrap_or_else(|| panic!("Kennzahl „{name}“ fehlt in {:?}", v.kennzahlen.iter().map(|k| &k.name).collect::<Vec<_>>()))
}

fn glocke(name: &str, f0: f64, gain_db: f64) -> Messdatei {
    let (a, e) = muster::glockenfall(name, name, f0, gain_db, LAENGE);
    messdatei(&a, &e)
}

/// Frequenzpunkt des Rasters, der 1 kHz am nächsten liegt.
fn mittenfrequenz() -> f64 {
    let Ergebnis::Frequenzgang(f) = glocke("raster", 1000.0, 0.0).ergebnis else { unreachable!() };
    f.frequenz_hz.iter().copied().min_by(|a, b| (a - 1000.0).abs().total_cmp(&(b - 1000.0).abs())).unwrap()
}

fn tanh_fall(name: &str, drive: f64, gerade: f64) -> Messdatei {
    let toene: Vec<(usize, f64)> = [-12.0f64, 0.0].iter().map(|p| (85, 10f64.powf(p / 20.0))).collect();
    let (a, e) = muster::obertonfall(name, kandidat(name, "", &[]), 4096, &toene, |x| (drive * x).tanh() + gerade * x * x, true);
    messdatei(&a, &e)
}

fn kennlinie(name: &str, k: Kompressor) -> Messdatei {
    let (a, e) = muster::kennlinienfall(name, name, k, 0.0, true);
    messdatei(&a, &e)
}

fn sprung(name: &str, k: Kompressor) -> Messdatei {
    let (a, e) = muster::sprungfall(name, name, k);
    messdatei(&a, &e)
}

#[test]
fn zwei_glocken_mit_einem_halben_db_unterschied() {
    // Toleranzen, Abschnitt 8: größte Abweichung 0,5 dB ± 0,001 dB bei der Mittenfrequenz.
    // Die Mitte der Glocke liegt auf einem Frequenzpunkt des Rasters, damit dort gemessen wird.
    let f0 = mittenfrequenz();
    assert!((f0 - 1000.0).abs() < 20.0);
    let (a, b) = (glocke("Original", f0, 6.0), glocke("Nachbau", f0, 6.5));
    let v = ausgabe::vergleichen(&a, &b).unwrap();
    assert_eq!((v.art.as_str(), v.name_a.as_str(), v.name_b.as_str()), ("frequenzgang", "Original", "Nachbau"));

    let groesste = zahl(&v, "Betrag: größte Abweichung");
    assert!((groesste.wert - 0.5).abs() <= 0.001, "{}", groesste.wert);
    assert_eq!(groesste.einheit, "dB");
    assert_eq!(groesste.bei, format!("{:.1} Hz", f0).replace('.', ","));
    let mittel = zahl(&v, "Betrag: mittlere Abweichung (RMS)");
    assert!(mittel.wert > 0.01 && mittel.wert < groesste.wert);
    let phase = zahl(&v, "Phase: größte Abweichung");
    assert!(phase.wert > 0.5 && phase.wert < 5.0 && phase.einheit == "Grad" && phase.bei.ends_with(" Hz"), "{phase:?}");
    assert_eq!(zahl(&v, "Latenz gemeldet: B − A").wert, 0.0);
    assert_eq!(zahl(&v, "Latenz gemessen: B − A").wert, 0.0);

    // Differenzkurve B − A: positiv, Spitze 0,5 dB an derselben Stelle
    let kurve = v.kurven.iter().find(|k| k.name == "Betrag B − A").unwrap();
    assert_eq!((kurve.x_einheit.as_str(), kurve.y_einheit.as_str()), ("Hz", "dB"));
    let (i, max) = kurve.y.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    assert!((max - 0.5).abs() <= 0.001 && kurve.x[i] == f0);
    assert!(kurve.y.iter().all(|d| *d > -1e-6));

    // Umgekehrt: dieselbe Größe (Betrag der Abweichung), die Kurve mit anderem Vorzeichen
    let w = ausgabe::vergleichen(&b, &a).unwrap();
    assert!((zahl(&w, "Betrag: größte Abweichung").wert - 0.5).abs() <= 0.001);
    assert!(w.kurven[0].y.iter().all(|d| *d < 1e-6));

    // Auf der Platte: vergleich.json exakt zurück, Fazit im Bericht, Bilder daneben
    let dir = ordner("glocken");
    let geschrieben = ausgabe::vergleich_schreiben(&dir, &a, &b).unwrap();
    assert_eq!(geschrieben, v);
    assert_eq!(ausgabe::vergleich_lesen(&dir).unwrap(), v);
    let text = std::fs::read_to_string(dir.join("vergleich.md")).unwrap();
    let fazit = format!("**Größte Abweichung des Betrags: 0,500 dB bei {}.**", groesste.bei);
    for wort in [
        "# Vergleich: Original gegen Nachbau\n",
        fazit.as_str(),
        "| Betrag: größte Abweichung | 0,500 dB |",
        "![Betrag: beide Kurven und Differenz](betrag.svg)",
        "Alle Differenzen sind B − A.",
    ] {
        assert!(text.contains(wort), "{wort} fehlt in\n{text}");
    }
    for datei in ["vergleich.json", "vergleich.md", "betrag.svg", "phase.svg", "gruppenlaufzeit.svg"] {
        assert!(dir.join(datei).is_file(), "{datei}");
    }
}

#[test]
fn ein_ergebnis_gegen_sich_selbst_ergibt_ueberall_exakt_null() {
    let faelle = [glocke("Glocke", 1000.0, 6.0), tanh_fall("Verzerrer", 2.0, 0.0), kennlinie("Kompressor", KOMPRESSOR), sprung("Kompressor", KOMPRESSOR)];
    for m in &faelle {
        let v = ausgabe::vergleichen(m, m).unwrap();
        assert!(!v.kennzahlen.is_empty() && !v.kurven.is_empty(), "{}", v.art);
        for k in &v.kennzahlen {
            assert!(k.wert == 0.0 && k.wert.is_sign_positive(), "{}: {} = {:e}", v.art, k.name, k.wert);
        }
        for kurve in &v.kurven {
            assert!(!kurve.x.is_empty() && kurve.x.len() == kurve.y.len(), "{}: {}", v.art, kurve.name);
            assert!(kurve.y.iter().all(|d| *d == 0.0), "{}: {}", v.art, kurve.name);
        }
        // Gleiche Namen bekommen einen Zusatz, damit die Legende eindeutig bleibt
        assert_ne!(v.name_a, v.name_b);
        let dir = ordner(&format!("selbst-{}", v.art));
        ausgabe::vergleich_schreiben(&dir, m, m).unwrap();
        let text = std::fs::read_to_string(dir.join("vergleich.md")).unwrap();
        assert!(text.contains("**Die beiden Ergebnisse sind gleich: Alle Abweichungen sind exakt 0.**"), "{text}");
    }
}

#[test]
fn was_nicht_zusammenpasst_ist_ein_fehler() {
    let g = glocke("Glocke", 1000.0, 6.0);
    // verschiedene Arten
    let f = ausgabe::vergleichen(&g, &kennlinie("Kompressor", KOMPRESSOR)).unwrap_err();
    assert!(f.contains("frequenzgang") && f.contains("kennlinie") && f.contains("Glocke") && f.contains("Kompressor"), "{f}");
    assert!(ausgabe::vergleichen(&tanh_fall("V", 2.0, 0.0), &sprung("K", KOMPRESSOR)).is_err());
    // gleiche Art, anderer Plan
    let (a, e) = muster::glockenfall("kurz", "Glocke", 1000.0, 6.0, 4096 - 64);
    let f = ausgabe::vergleichen(&g, &messdatei(&a, &e)).unwrap_err();
    assert!(f.contains("verschiedenen Testsignalen"), "{f}");
    // andere Abtastrate
    let mut andere = g.clone();
    andere.fall.abtastrate = 44_100;
    let f = ausgabe::vergleichen(&g, &andere).unwrap_err();
    assert!(f.contains("Abtastraten"), "{f}");
    // Nichts wird geschrieben, wenn der Vergleich scheitert
    let dir = ordner("fehler");
    assert!(ausgabe::vergleich_schreiben(&dir, &g, &andere).is_err());
    assert!(!dir.exists());
}

#[test]
fn verschiedene_raster_nur_gemeinsame_punkte() {
    let f0 = mittenfrequenz();
    let (a, mut b) = (glocke("Original", f0, 6.0), glocke("Nachbau", f0, 6.5));
    // B hat wie ein Sweep Punkte ausgelassen: die tiefsten zehn und jeden siebten
    let Ergebnis::Frequenzgang(fb) = &mut b.ergebnis else { unreachable!() };
    let vorher = fb.bin.len();
    let bleibt: Vec<usize> = (0..vorher).filter(|i| *i >= 10 && (i % 7 != 0 || fb.frequenz_hz[*i] == f0)).collect();
    fb.bin = bleibt.iter().map(|i| fb.bin[*i]).collect();
    fb.frequenz_hz = bleibt.iter().map(|i| fb.frequenz_hz[*i]).collect();
    fb.betrag_db = bleibt.iter().map(|i| fb.betrag_db[*i]).collect();
    fb.phase_grad = bleibt.iter().map(|i| fb.phase_grad[*i]).collect();
    fb.gruppenlaufzeit_samples = bleibt.iter().map(|i| fb.gruppenlaufzeit_samples[*i]).collect();

    let v = ausgabe::vergleichen(&a, &b).unwrap();
    let raster = zahl(&v, "Raster: gemeinsame Punkte");
    assert_eq!(raster.wert, bleibt.len() as f64);
    assert_eq!(raster.bei, format!("A hat {vorher}, B hat {}", bleibt.len()));
    assert_eq!(v.kurven[0].x.len(), bleibt.len());
    assert!((zahl(&v, "Betrag: größte Abweichung").wert - 0.5).abs() <= 0.001);
    let dir = ordner("raster");
    ausgabe::vergleich_schreiben(&dir, &a, &b).unwrap();
    let text = std::fs::read_to_string(dir.join("vergleich.md")).unwrap();
    assert!(text.contains(&format!("Verglichen sind nur die {} gemeinsamen Frequenzpunkte.", bleibt.len())), "{text}");

    // Gleiche Messung, aber B mit doppelter FFT-Länge (wie bei anderer Latenz): Die Punkte
    // heißen anders, gemeinsam sind die mit exakt gleicher Frequenz.
    let mut c = a.clone();
    let Ergebnis::Frequenzgang(fc) = &mut c.ergebnis else { unreachable!() };
    fc.fft_laenge *= 2;
    for k in fc.bin.iter_mut() {
        *k *= 2;
    }
    let v = ausgabe::vergleichen(&a, &c).unwrap();
    assert!(v.kennzahlen.iter().all(|k| k.wert == 0.0), "{:?}", v.kennzahlen);
    assert_eq!(v.kurven[0].x.len(), vorher);

    // Kein gemeinsamer Punkt: Fehler
    let Ergebnis::Frequenzgang(fc) = &mut c.ergebnis else { unreachable!() };
    for k in fc.bin.iter_mut() {
        *k += 1;
    }
    let f = ausgabe::vergleichen(&a, &c).unwrap_err();
    assert!(f.contains("keinen gemeinsamen Frequenzpunkt"), "{f}");
}

#[test]
fn obertoene_unterschiede_je_ton() {
    let (a, b) = (tanh_fall("Original", 2.0, 0.0), tanh_fall("Nachbau", 2.0, 0.0));
    // B: dritter Oberton des zweiten Tons 1 dB lauter, THD 0,25 dB höher
    let mut b = b;
    let Ergebnis::Harmonische(hb) = &mut b.ergebnis else { unreachable!() };
    let dritter = hb.toene[1].harmonische.iter_mut().find(|o| o.ordnung == 3).unwrap();
    dritter.pegel_dbfs += 1.0;
    let frequenz = dritter.frequenz_hz;
    hb.toene[1].thd_db += 0.25;
    hb.toene[0].grundton_dbfs -= 0.125;

    let v = ausgabe::vergleichen(&a, &b).unwrap();
    let ton1 = "Ton 1 (996 Hz, −12,0 dBFS)";
    let ton2 = "Ton 2 (996 Hz, 0,0 dBFS)";
    assert_eq!(zahl(&v, &format!("{ton1}: Grundton B − A")).wert, -0.125);
    assert_eq!(zahl(&v, &format!("{ton1}: größter Unterschied eines Obertons")).wert, 0.0);
    assert_eq!(zahl(&v, &format!("{ton2}: THD B − A")).wert, 0.25);
    assert_eq!(zahl(&v, &format!("{ton2}: THD+N B − A")).wert, 0.0);
    assert_eq!(zahl(&v, &format!("{ton2}: Alias-Summe B − A")).wert, 0.0);
    let groesster = zahl(&v, &format!("{ton2}: größter Unterschied eines Obertons"));
    assert!((groesster.wert - 1.0).abs() < 1e-12);
    assert_eq!(groesster.bei, format!("Ordnung 3, {:.1} Hz", frequenz).replace('.', ","));
    // Kurve über der Ordnung, Ordnung 1 ist der Grundton
    let kurve = v.kurven.iter().find(|k| k.name == format!("{ton2}: Obertöne B − A")).unwrap();
    assert_eq!((kurve.x_einheit.as_str(), kurve.x[0], kurve.y[0]), ("Ordnung", 1.0, 0.0));
    let i = kurve.x.iter().position(|o| *o == 3.0).unwrap();
    assert!((kurve.y[i] - 1.0).abs() < 1e-12);

    // Obertöne unter −120 dBFS zählen wie −120: Rundungsrauschen ist kein Unterschied
    let mut a2 = a.clone();
    let mut c = a.clone();
    let Ergebnis::Harmonische(ha) = &mut a2.ergebnis else { unreachable!() };
    let Ergebnis::Harmonische(hc) = &mut c.ergebnis else { unreachable!() };
    ha.toene[0].harmonische[0].pegel_dbfs = -150.0;
    hc.toene[0].harmonische[0].pegel_dbfs = -125.0;
    let v = ausgabe::vergleichen(&a2, &c).unwrap();
    assert_eq!(zahl(&v, &format!("{ton1}: größter Unterschied eines Obertons")).wert, 0.0);
    // Liegt einer der beiden darüber, zählt der Abstand zu −120 dBFS
    let Ergebnis::Harmonische(hc) = &mut c.ergebnis else { unreachable!() };
    hc.toene[0].harmonische[0].pegel_dbfs = -110.0;
    let v = ausgabe::vergleichen(&a2, &c).unwrap();
    let k = zahl(&v, &format!("{ton1}: größter Unterschied eines Obertons"));
    assert!((k.wert - 10.0).abs() < 1e-12 && k.bei.starts_with("Ordnung 2,"), "{k:?}");

    // Ein echter gerader Oberton, den A nicht hat, fällt auf
    let v = ausgabe::vergleichen(&a, &tanh_fall("Nachbau", 2.0, 0.01)).unwrap();
    let k = zahl(&v, &format!("{ton2}: größter Unterschied eines Obertons"));
    assert!(k.wert > 20.0 && k.bei.starts_with("Ordnung 2,"), "{k:?}");
    let text = {
        let dir = ordner("obertoene");
        ausgabe::vergleich_schreiben(&dir, &a, &tanh_fall("Nachbau", 2.0, 0.01)).unwrap();
        std::fs::read_to_string(dir.join("vergleich.md")).unwrap()
    };
    assert!(text.contains("**Größte Abweichung eines Obertons: ") && text.contains("dB bei Ton 2 (996 Hz, 0,0 dBFS), Ordnung 2, "), "{text}");

    // Andere Töne: Fehler
    let mut d = a.clone();
    let Ergebnis::Harmonische(hd) = &mut d.ergebnis else { unreachable!() };
    hd.toene.pop();
    assert!(ausgabe::vergleichen(&a, &d).is_err());
}

#[test]
fn kennlinie_und_zeitverhalten_unterschiede() {
    let nachbau = Kompressor { schwelle_db: -19.0, ratio: 3.6, knie_db: 8.0, attack_s: 0.013, release_s: 0.080, ..KOMPRESSOR };

    let (a, b) = (kennlinie("Original", KOMPRESSOR), kennlinie("Nachbau", nachbau));
    let v = ausgabe::vergleichen(&a, &b).unwrap();
    assert!((zahl(&v, "Schwelle B − A").wert - 1.0).abs() < 1e-12);
    assert!((zahl(&v, "Ratio B − A").wert + 0.4).abs() < 1e-12);
    assert!((zahl(&v, "Knie B − A").wert - 2.0).abs() < 1e-12);
    assert_eq!(zahl(&v, "Aufholung B − A").wert, 0.0);
    // Größte Abweichung bei 0 dBFS: dort liegen die Kennlinien am weitesten auseinander
    let soll = nachbau.aus(0.0) - KOMPRESSOR.aus(0.0);
    let groesste = zahl(&v, "Ausgangspegel: größte Abweichung");
    assert!((groesste.wert - soll.abs()).abs() < 1e-9 && groesste.bei == "0,0 dBFS am Eingang", "{groesste:?}");
    let mittel = zahl(&v, "Ausgangspegel: mittlere Abweichung (RMS)").wert;
    assert!(mittel > 0.0 && mittel < groesste.wert);
    let kurve = &v.kurven[0];
    assert_eq!((kurve.name.as_str(), kurve.x.len(), kurve.x[0], kurve.y[0]), ("Ausgangspegel B − A", 31, -60.0, 0.0));
    // Nur eine Seite mit Anpassung: kein Unterschied von Schwelle und Ratio, aber kein Fehler
    let (aa, ae) = muster::kennlinienfall("b", "Ohne Anpassung", nachbau, 0.0, false);
    let v = ausgabe::vergleichen(&a, &messdatei(&aa, &ae)).unwrap();
    assert!(!v.kennzahlen.iter().any(|k| k.name.starts_with("Schwelle")));
    assert!(zahl(&v, "Ausgangspegel: größte Abweichung").wert > 1.0);

    let (a, b) = (sprung("Original", KOMPRESSOR), sprung("Nachbau", nachbau));
    let v = ausgabe::vergleichen(&a, &b).unwrap();
    let s1 = "Sprung 1 (−30,0 → −6,0 dBFS)";
    let s2 = "Sprung 2 (−6,0 → −30,0 dBFS)";
    let t63 = zahl(&v, &format!("{s1}: t63 B − A"));
    assert!((t63.wert - 3.0).abs() < 1e-9 && t63.einheit == "ms", "{t63:?}");
    assert!((zahl(&v, &format!("{s2}: t63 B − A")).wert + 20.0).abs() < 1e-9);
    assert!((zahl(&v, &format!("{s2}: tau B − A")).wert + 20.0).abs() < 1e-9);
    assert!((zahl(&v, &format!("{s1}: t10–90 B − A")).wert - 3.0 * 9f64.ln()).abs() < 1e-9);
    let endwert = zahl(&v, &format!("{s1}: Endwert B − A"));
    assert!(endwert.wert > 0.5 && endwert.einheit == "dB", "{endwert:?}");
    let verlauf = zahl(&v, "Verlauf: größte Abweichung");
    assert!(verlauf.wert >= endwert.wert && verlauf.bei.ends_with(" s"), "{verlauf:?}");
    let kurve = v.kurven.iter().find(|k| k.name == "Verstärkung B − A").unwrap();
    assert_eq!((kurve.x_einheit.as_str(), kurve.y_einheit.as_str()), ("s", "dB"));
    assert!(kurve.x.len() > 1000 && kurve.y[0] == 0.0);

    // Zeiten, die es nur auf einer Seite gibt, werden nicht verglichen
    let mut c = b.clone();
    let Ergebnis::Zeitverhalten(zc) = &mut c.ergebnis else { unreachable!() };
    zc.spruenge[0].t63_s = None;
    let v = ausgabe::vergleichen(&a, &c).unwrap();
    assert!(!v.kennzahlen.iter().any(|k| k.name == format!("{s1}: t63 B − A")));
    assert!(v.kennzahlen.iter().any(|k| k.name == format!("{s1}: tau B − A")));
    let dir = ordner("zeit");
    ausgabe::vergleich_schreiben(&dir, &a, &c).unwrap();
    assert!(std::fs::read_to_string(dir.join("vergleich.md")).unwrap().contains("t63 gibt es nur bei einem der beiden Ergebnisse."));
}
