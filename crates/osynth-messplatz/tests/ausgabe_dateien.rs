//! Paket Ausgabe: Dateien eines Falls. WAV bitgenau, JSON exakt hin und zurück, zwei Läufe
//! bytegleich, Übersicht und Hashes.
#[path = "ausgabe_muster/mod.rs"]
mod muster;

use muster::{KOMPRESSOR, kandidat, messdatei};
use osynth_messplatz::aufnahme::{Aufnahme, Stereo};
use osynth_messplatz::ausgabe;
use osynth_messplatz::ergebnis::Ergebnis;
use std::path::{Path, PathBuf};

const LAENGE: usize = 8192 - 64;

fn ordner(name: &str) -> PathBuf {
    let p = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ausgabe_dateien").join(name);
    let _ = std::fs::remove_dir_all(&p);
    p
}

fn pegel(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// Je Art ein Fall mit Namen.
fn alle_faelle() -> Vec<(&'static str, Aufnahme, Ergebnis)> {
    let (a1, e1) = muster::glockenfall("glocke", "Prüfgerät Glocke", 1000.0, 6.0, LAENGE);
    let toene: Vec<(usize, f64)> = [-12.0, 0.0].iter().map(|p| (85, pegel(*p))).collect();
    let (a2, e2) =
        muster::obertonfall("tanh", kandidat("Verzerrer tanh", "referenz:{\"geraet\":\"tanh\",\"drive\":2.0}", &[]), 4096, &toene, |x| (2.0 * x).tanh(), true);
    let (a3, e3) = muster::kennlinienfall("kennlinie", "OSYNTH Kompressor", KOMPRESSOR, 0.02, true);
    let (a4, e4) = muster::sprungfall("sprung", "OSYNTH Kompressor", KOMPRESSOR);
    vec![("glocke", a1, e1), ("tanh", a2, e2), ("kennlinie", a3, e3), ("sprung", a4, e4)]
}

#[test]
fn wav_hin_und_zurueck_bitgleich() {
    let (mut a, e) = muster::glockenfall("glocke", "Prüfgerät Glocke", 1000.0, 6.0, LAENGE);
    // Heikle Werte und zufällige Bitmuster, links und rechts verschieden
    let n = a.stimulus.len();
    let heikel = [
        0.0f32,
        -0.0,
        f32::MIN_POSITIVE,
        -f32::MIN_POSITIVE,
        1e-45,
        -1e-45,
        1.1e-39,
        f32::EPSILON,
        f32::MAX,
        f32::MIN,
        1.0,
        -1.0,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ];
    let mut s: u32 = 0x9e37_79b9;
    let mut bits = || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        f32::from_bits(s)
    };
    let mut l: Vec<f32> = heikel.to_vec();
    l.push(f32::from_bits(0x7fc0_1234)); // NaN mit Nutzlast
    while l.len() < n {
        l.push(bits());
    }
    let r: Vec<f32> = (0..n).map(|_| bits()).collect();
    a.antwort = Stereo { l, r };
    let dir = ordner("wav");
    ausgabe::fall_schreiben(&dir, &a, &e).unwrap();
    let zurueck = ausgabe::aufnahme_lesen(&dir).unwrap();
    assert_eq!(zurueck.fall, a.fall);
    for (was, alt, neu) in [
        ("stimulus l", &a.stimulus.l, &zurueck.stimulus.l),
        ("stimulus r", &a.stimulus.r, &zurueck.stimulus.r),
        ("antwort l", &a.antwort.l, &zurueck.antwort.l),
        ("antwort r", &a.antwort.r, &zurueck.antwort.r),
    ] {
        assert_eq!(alt.len(), neu.len(), "{was}");
        for (i, (x, y)) in alt.iter().zip(neu.iter()).enumerate() {
            assert_eq!(x.to_bits(), y.to_bits(), "{was}, Sample {i}");
        }
    }
    // Kopf der Datei: RIFF/WAVE, zwei Kanäle, Abtastrate des Falls, 32 Bit, Gleitkomma
    let b = std::fs::read(dir.join("antwort.wav")).unwrap();
    assert_eq!(&b[0..4], b"RIFF");
    assert_eq!(&b[8..16], b"WAVEfmt ");
    let format = u16::from_le_bytes([b[20], b[21]]);
    assert_eq!(u16::from_le_bytes([b[22], b[23]]), 2);
    assert_eq!(u32::from_le_bytes([b[24], b[25], b[26], b[27]]), a.fall.abtastrate);
    assert_eq!(u16::from_le_bytes([b[34], b[35]]), 32);
    // 3 = IEEE-Gleitkomma, 0xFFFE = erweitertes Format mit Unterformat 3
    assert!(format == 3 || (format == 0xfffe && u16::from_le_bytes([b[44], b[45]]) == 3), "Format {format:#x}");
}

#[test]
fn json_hin_und_zurueck_gleich() {
    for (name, a, e) in alle_faelle() {
        let dir = ordner(&format!("json-{name}"));
        ausgabe::fall_schreiben(&dir, &a, &e).unwrap();
        let m = ausgabe::messdatei_lesen(&dir).unwrap();
        assert_eq!(m, messdatei(&a, &e), "{name}: daten.json");
        let zurueck = ausgabe::aufnahme_lesen(&dir).unwrap();
        assert_eq!(zurueck, a, "{name}: Aufnahme");

        // Gültiges JSON, lesbar gesetzt: Reihen in einer Zeile, Felder in fester Reihenfolge
        for datei in ["fall.json", "daten.json"] {
            let text = std::fs::read_to_string(dir.join(datei)).unwrap();
            let wert: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(|f| panic!("{name}/{datei}: {f}"));
            assert!(wert.is_object());
            assert!(text.ends_with("}\n"));
            assert!(text.lines().count() < 400, "{name}/{datei}: {} Zeilen", text.lines().count());
        }
        let text = std::fs::read_to_string(dir.join("fall.json")).unwrap();
        let lage = |feld: &str| text.find(&format!("\"{feld}\"")).unwrap_or_else(|| panic!("{feld} fehlt"));
        assert!(lage("schema") < lage("name") && lage("name") < lage("abtastrate") && lage("abtastrate") < lage("kandidat") && lage("kandidat") < lage("plan"));
    }
    let dir = ordner("json-glocke");
    let (a, e) = muster::glockenfall("glocke", "Prüfgerät Glocke", 1000.0, 6.0, LAENGE);
    ausgabe::fall_schreiben(&dir, &a, &e).unwrap();
    let text = std::fs::read_to_string(dir.join("daten.json")).unwrap();
    let zeile = text.lines().find(|z| z.trim_start().starts_with("\"betrag_db\": [")).expect("betrag_db in einer Zeile");
    assert!(zeile.trim_end().ends_with("],"));
    assert!(zeile.matches(", ").count() > 100);
}

#[test]
fn zwei_laeufe_sind_bytegleich() {
    let schreiben = |dir: &Path, zeit_ns: f64| {
        let faelle = alle_faelle();
        for (name, a, e) in &faelle {
            ausgabe::fall_schreiben(&dir.join("faelle").join(name), a, e).unwrap();
        }
        let (a, e) = &(faelle[0].1.clone(), faelle[0].2.clone());
        let soll = muster::glocke_soll(1000.0, 6.0, LAENGE);
        ausgabe::fall_schreiben_mit_bezug(&dir.join("faelle/glocke-soll"), a, e, Some(("Sollkurve", &soll))).unwrap();
        let (b_a, b_e) = muster::glockenfall("glocke", "Nachbau", 1000.0, 6.5, LAENGE);
        ausgabe::vergleich_schreiben(&dir.join("vergleiche/glocke"), &messdatei(a, e), &messdatei(&b_a, &b_e)).unwrap();
        // Die CPU-Messung ist in jedem Lauf anders
        let mut leistung = muster::leistung();
        leistung.median_ns = zeit_ns;
        ausgabe::leistung_schreiben(&dir.join("faelle/glocke"), &leistung).unwrap();
        ausgabe::uebersicht_schreiben(dir, "Prüfreihe", "Zwei Läufe müssen gleich sein.").unwrap();
    };
    let (eins, zwei) = (ordner("lauf-1"), ordner("lauf-2"));
    schreiben(&eins, 41_000.0);
    schreiben(&zwei, 57_500.0);

    let ausnahmen = ["leistung.json", "leistung.md"];
    let h1 = ausgabe::hashes(&eins, &ausnahmen).unwrap();
    let h2 = ausgabe::hashes(&zwei, &ausnahmen).unwrap();
    assert!(h1.len() > 40, "{} Dateien", h1.len());
    assert_eq!(h1, h2);
    for name in [
        "faelle/glocke/fall.json",
        "faelle/glocke/antwort.wav",
        "faelle/glocke/bericht.md",
        "faelle/glocke/betrag.svg",
        "vergleiche/glocke/vergleich.json",
        "uebersicht.md",
    ] {
        let hash = h1.get(name).unwrap_or_else(|| panic!("{name} fehlt in {:?}", h1.keys().collect::<Vec<_>>()));
        assert_eq!(hash.len(), 64);
        assert!(hash.bytes().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
    }
    assert!(!h1.keys().any(|k| k.ends_with("leistung.json") || k.ends_with("leistung.md")));

    // Ohne die Ausnahmen fällt genau die CPU-Messung auf
    let alle1 = ausgabe::hashes(&eins, &[]).unwrap();
    let alle2 = ausgabe::hashes(&zwei, &[]).unwrap();
    let verschieden: Vec<&String> = alle1.keys().filter(|k| alle1.get(*k) != alle2.get(*k)).collect();
    assert_eq!(verschieden, ["faelle/glocke/leistung.json", "faelle/glocke/leistung.md"]);

    // Bekannter Hash: leere Datei
    let leer = ordner("leer");
    std::fs::create_dir_all(leer.join("unter")).unwrap();
    std::fs::write(leer.join("unter/nichts"), b"").unwrap();
    let h = ausgabe::hashes(&leer, &[]).unwrap();
    assert_eq!(h.get("unter/nichts").map(String::as_str), Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"));
    assert!(ausgabe::hashes(&leer.join("gibt-es-nicht"), &[]).is_err());
}

#[test]
fn leistung_vor_oder_nach_dem_fall_ergibt_denselben_bericht() {
    let (a, e) = muster::glockenfall("glocke", "Prüfgerät Glocke", 1000.0, 6.0, LAENGE);
    let (erst, dann) = (ordner("leistung-danach"), ordner("leistung-davor"));
    ausgabe::fall_schreiben(&erst, &a, &e).unwrap();
    let ohne = std::fs::read_to_string(erst.join("bericht.md")).unwrap();
    assert!(!ohne.contains("CPU-Last"));
    ausgabe::leistung_schreiben(&erst, &muster::leistung()).unwrap();
    ausgabe::leistung_schreiben(&erst, &muster::leistung()).unwrap(); // zweimal ändert nichts

    ausgabe::leistung_schreiben(&dann, &muster::leistung()).unwrap();
    ausgabe::fall_schreiben(&dann, &a, &e).unwrap();

    let b1 = std::fs::read_to_string(erst.join("bericht.md")).unwrap();
    let b2 = std::fs::read_to_string(dann.join("bericht.md")).unwrap();
    assert_eq!(b1, b2);
    assert_eq!(b1.matches("## CPU-Last").count(), 1);
    // Keine Zahl der Messung im Bericht, nur der Verweis
    assert!(b1.contains("(leistung.md)") && !b1.contains("41,2"));
    let md = std::fs::read_to_string(erst.join("leistung.md")).unwrap();
    assert!(md.contains("| Median | 41,2 µs | 0,39 % |"), "{md}");
    let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(erst.join("leistung.json")).unwrap()).unwrap();
    assert_eq!(json["bloecke"], 927);
}

#[test]
fn uebersicht_nennt_alle_faelle_sortiert() {
    let dir = ordner("uebersicht");
    for (name, a, e) in alle_faelle() {
        ausgabe::fall_schreiben(&dir.join("reihe-b").join(name), &a, &e).unwrap();
    }
    let (a, e) = muster::glockenfall("glocke", "Prüfgerät Glocke", 1000.0, 6.0, LAENGE);
    ausgabe::fall_schreiben(&dir.join("reihe-a/x"), &a, &e).unwrap();
    ausgabe::fall_schreiben(&dir.join("reihe-a/x-2"), &a, &e).unwrap();
    let (b_a, b_e) = muster::glockenfall("glocke", "Nachbau", 1000.0, 6.5, LAENGE);
    ausgabe::vergleich_schreiben(&dir.join("vergleich"), &messdatei(&a, &e), &messdatei(&b_a, &b_e)).unwrap();

    let anzahl = ausgabe::uebersicht_schreiben(&dir, "Meine Reihe", "Ein Satz dazu.").unwrap();
    assert_eq!(anzahl, 6);
    let text = std::fs::read_to_string(dir.join("uebersicht.md")).unwrap();
    assert!(text.starts_with("# Meine Reihe\n\nEin Satz dazu.\n"));
    let lagen: Vec<usize> = [
        "(<reihe-a/x/bericht.md>)",
        "(<reihe-a/x-2/bericht.md>)",
        "(<reihe-b/glocke/bericht.md>)",
        "(<reihe-b/kennlinie/bericht.md>)",
        "(<reihe-b/sprung/bericht.md>)",
        "(<reihe-b/tanh/bericht.md>)",
    ]
    .iter()
    .map(|v| text.find(v).unwrap_or_else(|| panic!("{v} fehlt in\n{text}")))
    .collect();
    assert!(lagen.windows(2).all(|w| w[0] < w[1]), "Reihenfolge: {lagen:?}");
    for wort in [
        "Frequenzgang",
        "Obertöne",
        "Kennlinie",
        "Zeitverhalten",
        "Prüfgerät Glocke",
        "Schwelle −20,00 dBFS",
        "t63 10,0 ms",
        "(<vergleich/vergleich.md>)",
        "Größte Abweichung des Betrags",
    ] {
        assert!(text.contains(wort), "{wort} fehlt in\n{text}");
    }
    // Ein zweiter Aufruf ergibt dieselbe Datei (die Übersicht zählt sich nicht selbst mit)
    ausgabe::uebersicht_schreiben(&dir, "Meine Reihe", "Ein Satz dazu.").unwrap();
    assert_eq!(text, std::fs::read_to_string(dir.join("uebersicht.md")).unwrap());

    let leer = ordner("uebersicht-leer");
    std::fs::create_dir_all(&leer).unwrap();
    assert_eq!(ausgabe::uebersicht_schreiben(&leer, "Leer", "").unwrap(), 0);
    assert!(std::fs::read_to_string(leer.join("uebersicht.md")).unwrap().contains("Keine Fälle gefunden."));
}

#[test]
fn bericht_hat_tabellen_und_dezimalkomma() {
    let dir = ordner("bericht");
    let (a, e) = muster::glockenfall("glocke", "Prüfgerät Glocke", 1000.0, 6.0, LAENGE);
    ausgabe::fall_schreiben_mit_bezug(&dir, &a, &e, Some(("Sollkurve", &muster::glocke_soll(1000.0, 6.0, LAENGE)))).unwrap();
    let text = std::fs::read_to_string(dir.join("bericht.md")).unwrap();
    for wort in [
        "# Prüfgerät Glocke: Frequenzgang\n",
        "## Was gemessen wurde",
        "| Kandidat | Prüfgerät Glocke |",
        "| Parameter „Gain“ | +6,0 dB (normiert 0,6000) |",
        "| Abtastrate | 48000 Hz |",
        "| Blockgröße | 512 Samples |",
        "| Gemeldete Latenz | 0 Samples",
        "| 1000 Hz |",
        "| 20000 Hz |",
        "| Größter Betrag (20 Hz bis 20 kHz) | +5,98 dB bei 1013,7 Hz |",
        "| Latenz gemessen (Spitze der Impulsantwort) | 0 Samples |",
        "![Betrag](betrag.svg)",
        "![Impulsantwort (Anfang)](impulsantwort.svg)",
        "## Abweichung von Sollkurve",
        "| Betrag: größte Abweichung |",
        "(abweichung.svg)",
    ] {
        assert!(text.contains(wort), "{wort} fehlt in\n{text}");
    }
    assert!(!text.contains("## Warnungen"));
    // Jedes eingebundene Bild liegt im Ordner
    for zeile in text.lines().filter(|z| z.starts_with("![")) {
        let datei = zeile.rsplit_once("](").unwrap().1.trim_end_matches(')');
        assert!(dir.join(datei).is_file(), "{datei}");
    }
    // Keine Zahl mit Dezimalpunkt außerhalb von Code (Beschreibung des Kandidaten, JSON des Prüfgeräts)
    for zeile in text.lines().filter(|z| !z.contains('`')) {
        let z: Vec<char> = zeile.chars().collect();
        for i in 1..z.len().saturating_sub(1) {
            assert!(!(z[i] == '.' && z[i - 1].is_ascii_digit() && z[i + 1].is_ascii_digit()), "Dezimalpunkt in: {zeile}");
        }
    }
}

#[test]
fn warnungen_stehen_in_klaren_saetzen_im_bericht() {
    let dir = ordner("warnungen");
    let (a, mut e) = muster::glockenfall("glocke", "Prüfgerät Glocke", 1000.0, 6.0, LAENGE);
    if let Ergebnis::Frequenzgang(f) = &mut e {
        f.abkling_db = Some(-87.3);
        f.rechts_abweichung_dbfs = -62.0;
    }
    ausgabe::fall_schreiben(&dir.join("f"), &a, &e).unwrap();
    let text = std::fs::read_to_string(dir.join("f/bericht.md")).unwrap();
    assert!(text.contains("## Warnungen"));
    assert!(text.contains("Die Impulsantwort ist im Messfenster nicht abgeklungen"), "{text}");
    assert!(text.contains("−87,3 dB"));
    assert!(text.contains("Linker und rechter Kanal sind verschieden"));

    let (a, mut e) = muster::kennlinienfall("kennlinie", "Gate", KOMPRESSOR, 2.5, true);
    if let Ergebnis::Kennlinie(k) = &mut e {
        k.punkte[7].drift_db = 0.4;
    }
    ausgabe::fall_schreiben(&dir.join("k"), &a, &e).unwrap();
    let text = std::fs::read_to_string(dir.join("k/bericht.md")).unwrap();
    assert!(text.contains("Nicht eingeschwungen: Bei 1 von 31 Pegeln"), "{text}");
    assert!(text.contains("Die Anpassung passt nicht"));
    assert!(text.contains("passt nicht zur gemessenen Kennlinie"));

    let (a, mut e) = muster::sprungfall("sprung", "OSYNTH Kompressor", KOMPRESSOR);
    if let Ergebnis::Zeitverhalten(z) = &mut e {
        z.streuung_db = 0.3;
        z.verfahren = "traeger".into();
    }
    ausgabe::fall_schreiben(&dir.join("z"), &a, &e).unwrap();
    let text = std::fs::read_to_string(dir.join("z/bericht.md")).unwrap();
    assert!(text.contains("Nicht eingeschwungen oder Phase gedreht"), "{text}");
    assert!(text.contains("Träger (über eine Periode gemittelt)"));

    assert_eq!(ausgabe::uebersicht_schreiben(&dir, "Warnungen", "").unwrap(), 3);
    assert!(std::fs::read_to_string(dir.join("uebersicht.md")).unwrap().contains("3 Fälle, 5 Warnungen."));
}

#[test]
fn falsche_eingaben_sind_fehler() {
    let dir = ordner("fehler");
    let (a, e) = muster::glockenfall("glocke", "Prüfgerät Glocke", 1000.0, 6.0, LAENGE);
    let (_, kennlinie) = muster::kennlinienfall("kennlinie", "OSYNTH Kompressor", KOMPRESSOR, 0.0, true);

    // Ergebnis passt nicht zum Plan
    let f = ausgabe::fall_schreiben(&dir.join("a"), &a, &kennlinie).unwrap_err();
    assert!(f.contains("passt nicht zum Plan"), "{f}");
    // Bezug anderer Art
    let f = ausgabe::fall_schreiben_mit_bezug(&dir.join("b"), &a, &e, Some(("Soll", &kennlinie))).unwrap_err();
    assert!(f.contains("Vergleich nicht möglich"), "{f}");
    // Antwort kürzer als das Testsignal
    let mut kurz = a.clone();
    kurz.antwort.l.pop();
    kurz.antwort.r.pop();
    assert!(ausgabe::fall_schreiben(&dir.join("c"), &kurz, &e).is_err());
    // NaN im Ergebnis: JSON kann das nicht, also Fehler statt einer Datei, die sich nicht lesen lässt
    let mut kaputt = e.clone();
    if let Ergebnis::Frequenzgang(f) = &mut kaputt {
        f.betrag_db[3] = f64::NAN;
    }
    let f = ausgabe::fall_schreiben(&dir.join("d"), &a, &kaputt).unwrap_err();
    assert!(f.contains("daten.json"), "{f}");
    // Nichts davon hat einen Ordner angelegt
    for name in ["a", "b", "c", "d"] {
        assert!(!dir.join(name).exists(), "{name}");
    }
    // Lesen, wo nichts liegt
    assert!(ausgabe::aufnahme_lesen(&dir.join("nichts")).is_err());
    assert!(ausgabe::messdatei_lesen(&dir.join("nichts")).is_err());
    // Kaputte Datei mit Zeilenangabe
    std::fs::create_dir_all(dir.join("e")).unwrap();
    std::fs::write(dir.join("e/daten.json"), "{\n  \"schema\": 1,\n  \"fall\": [,]\n}").unwrap();
    let f = ausgabe::messdatei_lesen(&dir.join("e")).unwrap_err();
    assert!(f.contains("daten.json") && f.contains("Zeile 3"), "{f}");
}
