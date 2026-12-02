//! Paket Ausgabe: Bilder. Jedes SVG ist wohlgeformt, enthält keine kaputten Zahlen und zeigt
//! die erwarteten Linien; leere und sehr kleine Ergebnisse bringen nichts zum Absturz.
#[path = "ausgabe_muster/mod.rs"]
mod muster;

use muster::{KOMPRESSOR, kandidat, messdatei};
use osynth_messplatz::aufnahme::{Abschnitt, PegelSegment, Plan, TonSegment};
use osynth_messplatz::ausgabe;
use osynth_messplatz::ergebnis::{Ergebnis, Frequenzgang, Harmonische, KennPunkt, Kennlinie, Sprung, Ton, Verlauf, Zeitverhalten};
use std::path::{Path, PathBuf};

const LAENGE: usize = 8192 - 64;
const BLAU: &str = "#257de0";
const ORANGE: &str = "#f47230";
const VIOLETT: &str = "#6a4ce2";
const GRAU: &str = "#9a9a9a";
const TINTE: &str = "#191919";

fn ordner(name: &str) -> PathBuf {
    let p = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ausgabe_bilder").join(name);
    let _ = std::fs::remove_dir_all(&p);
    p
}

fn bild(dir: &Path, name: &str) -> String {
    let text = std::fs::read_to_string(dir.join(name)).unwrap_or_else(|e| panic!("{}/{name}: {e}", dir.display()));
    pruefe_svg(name, &text);
    text
}

fn svg_namen(dir: &Path) -> Vec<String> {
    let mut namen: Vec<String> =
        std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".svg")).collect();
    namen.sort();
    namen
}

/// Alle SVG eines Ordners prüfen, Namen zurückgeben.
fn alle_bilder(dir: &Path) -> Vec<String> {
    let namen = svg_namen(dir);
    for n in &namen {
        bild(dir, n);
    }
    namen
}

fn pruefe_zeichen(name: &str, text: &str) {
    let mut rest = text;
    while let Some(i) = rest.find('&') {
        let danach = &rest[i..];
        assert!(["&amp;", "&lt;", "&gt;", "&quot;"].iter().any(|e| danach.starts_with(e)), "{name}: loses & in „{text}“");
        rest = &danach[1..];
    }
}

/// Wohlgeformt (jedes Tag geschlossen, Attribute in Anführungszeichen), feste Größe, heller
/// Hintergrund, keine NaN/inf, Koordinaten mit zwei Nachkommastellen, Beschriftung mit Komma.
fn pruefe_svg(name: &str, s: &str) {
    assert!(s.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"960\" height=\""), "{name}: Anfang");
    assert!(s.ends_with("</svg>\n"), "{name}: Ende");
    assert!(
        s.contains("<rect x=\"0\" y=\"0\" width=\"960\" height=\"420\" fill=\"#ffffff\"/>")
            || s.contains("<rect x=\"0\" y=\"0\" width=\"960\" height=\"640\" fill=\"#ffffff\"/>"),
        "{name}: Hintergrund"
    );
    assert!(s.contains("font-family=\"system-ui"), "{name}: Schrift");

    let mut stapel: Vec<&str> = Vec::new();
    let mut texte: Vec<&str> = Vec::new();
    let mut rest = s;
    loop {
        let Some(i) = rest.find('<') else {
            assert!(rest.trim().is_empty(), "{name}: Text nach dem Ende");
            break;
        };
        let davor = &rest[..i];
        assert!(!davor.contains('>'), "{name}: loses > in „{davor}“");
        pruefe_zeichen(name, davor);
        if stapel.last() == Some(&"text") || stapel.last() == Some(&"title") {
            texte.push(davor);
        } else {
            assert!(davor.trim().is_empty(), "{name}: Text außerhalb von <text>: „{davor}“");
        }
        let j = i + rest[i..].find('>').unwrap_or_else(|| panic!("{name}: Tag ohne Ende"));
        let tag = &rest[i + 1..j];
        assert!(!tag.contains('<'), "{name}: < im Tag „{tag}“");
        if let Some(zu) = tag.strip_prefix('/') {
            assert_eq!(stapel.pop(), Some(zu), "{name}: falsch geschlossen");
        } else {
            let innen = tag.strip_suffix('/').unwrap_or(tag);
            let tagname = innen.split_whitespace().next().unwrap_or_else(|| panic!("{name}: leeres Tag"));
            assert!(tagname.chars().all(|c| c.is_ascii_alphabetic()), "{name}: Tagname „{tagname}“");
            let attribute = &innen[tagname.len()..];
            assert_eq!(attribute.matches('"').count() % 2, 0, "{name}: Anführungszeichen in „{tag}“");
            pruefe_zeichen(name, attribute);
            if !tag.ends_with('/') {
                stapel.push(tagname);
            }
        }
        rest = &rest[j + 1..];
    }
    assert!(stapel.is_empty(), "{name}: offen geblieben: {stapel:?}");

    assert!(!s.contains("NaN"), "{name}: NaN");
    for stueck in s.split(['"', ' ', ',', '<', '>', '=', '(', ')']) {
        assert!(!matches!(stueck, "inf" | "-inf" | "+inf" | "infinity"), "{name}: inf");
    }
    // Koordinaten der Linienzüge: genau zwei Nachkommastellen
    for zeile in s.lines().filter(|z| z.starts_with("<polyline")) {
        let punkte = zeile.split("points=\"").nth(1).unwrap().split('"').next().unwrap();
        for zahl in punkte.split([' ', ',']) {
            let (ganz, nach) = zahl.split_once('.').unwrap_or_else(|| panic!("{name}: Koordinate „{zahl}“"));
            assert!(nach.len() == 2 && nach.bytes().all(|c| c.is_ascii_digit()), "{name}: Koordinate „{zahl}“");
            assert!(ganz.trim_start_matches('-').bytes().all(|c| c.is_ascii_digit()) && !ganz.is_empty(), "{name}: Koordinate „{zahl}“");
            assert_ne!(zahl, "-0.00", "{name}");
        }
    }
    // Beschriftung: Dezimalkomma, kein Dezimalpunkt
    for t in texte {
        let z: Vec<char> = t.chars().collect();
        for i in 1..z.len().saturating_sub(1) {
            assert!(!(z[i] == '.' && z[i - 1].is_ascii_digit() && z[i + 1].is_ascii_digit()), "{name}: Dezimalpunkt in „{t}“");
        }
    }
}

fn zeilen<'a>(s: &'a str, anfang: &str, enthaelt: &str) -> Vec<&'a str> {
    s.lines().filter(|z| z.starts_with(anfang) && z.contains(enthaelt)).collect()
}

fn zuege(s: &str, farbe: &str) -> usize {
    zeilen(s, "<polyline", &format!("stroke=\"{farbe}\"")).len()
}

fn striche(s: &str, farbe: &str) -> usize {
    zeilen(s, "<line", &format!("stroke=\"{farbe}\"")).len()
}

fn texte(s: &str) -> Vec<String> {
    s.lines()
        .filter(|z| z.starts_with("<text"))
        .map(|z| z.split_once('>').unwrap().1.trim_end_matches("</text>").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">"))
        .collect()
}

/// Punkte des ersten Linienzugs in dieser Farbe.
fn punkte(s: &str, farbe: &str) -> Vec<(f64, f64)> {
    let zeile = zeilen(s, "<polyline", &format!("stroke=\"{farbe}\""))[0];
    let p = zeile.split("points=\"").nth(1).unwrap().split('"').next().unwrap();
    p.split(' ').map(|xy| xy.split_once(',').unwrap()).map(|(x, y)| (x.parse().unwrap(), y.parse().unwrap())).collect()
}

/// Wo eine Frequenz auf der Achse von 20 Hz bis 20 kHz liegt (Feld von x = 76 bis 936).
fn x_von_frequenz(hz: f64) -> f64 {
    76.0 + 860.0 * (hz / 20.0).ln() / 1000f64.ln()
}

#[test]
fn frequenzgang_zeigt_die_kurve() {
    let dir = ordner("frequenzgang");
    let (a, e) = muster::glockenfall("glocke", "Prüfgerät Glocke", 1000.0, 6.0, LAENGE);
    ausgabe::fall_schreiben(&dir, &a, &e).unwrap();
    assert_eq!(alle_bilder(&dir), ["betrag.svg", "gruppenlaufzeit.svg", "impulsantwort.svg", "phase.svg"]);

    let betrag = bild(&dir, "betrag.svg");
    assert_eq!((zuege(&betrag, BLAU), zuege(&betrag, ORANGE)), (1, 0));
    let t = texte(&betrag);
    for wort in ["Betrag · Prüfgerät Glocke", "Frequenz in Hz", "Betrag in dB", "20", "1k", "20k", "0", "6"] {
        assert!(t.iter().any(|x| x == wort), "{wort} fehlt in {t:?}");
    }
    // Die Spitze der Kurve liegt bei 1 kHz, die Enden im Feld auf gleicher Höhe (0 dB)
    let p = punkte(&betrag, BLAU);
    let spitze = p.iter().copied().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    assert!((spitze.0 - x_von_frequenz(1000.0)).abs() < 8.0, "Spitze bei x = {}", spitze.0);
    let links = p.iter().find(|q| q.0 >= 76.0).unwrap();
    let rechts = p.iter().rev().find(|q| q.0 <= 936.0).unwrap();
    assert!((links.1 - rechts.1).abs() < 1.0 && links.1 - spitze.1 > 100.0, "{links:?} {rechts:?} {spitze:?}");
    // Achse an die Kurve angepasst: keine Striche weit außerhalb von 0 … 6 dB
    assert!(!t.iter().any(|x| x == "−20" || x == "40"), "{t:?}");

    for (name, achse) in
        [("phase.svg", "Phase in Grad"), ("gruppenlaufzeit.svg", "Gruppenlaufzeit in ms"), ("impulsantwort.svg", "Zeit in Samples (0 = Impuls)")]
    {
        let s = bild(&dir, name);
        assert_eq!(zuege(&s, BLAU), 1, "{name}");
        assert!(texte(&s).iter().any(|x| x == achse), "{name}: {achse}");
    }
}

#[test]
fn bezug_kommt_als_zweite_linie_und_als_differenz() {
    let dir = ordner("frequenzgang-bezug");
    let (a, e) = muster::glockenfall("glocke", "Prüfgerät Glocke", 1000.0, 6.0, LAENGE);
    let soll = muster::glocke_soll(1000.0, 6.0, LAENGE);
    ausgabe::fall_schreiben_mit_bezug(&dir, &a, &e, Some(("Sollkurve aus der Formel", &soll))).unwrap();
    assert_eq!(alle_bilder(&dir), ["abweichung.svg", "betrag.svg", "gruppenlaufzeit.svg", "impulsantwort.svg", "phase.svg"]);
    for name in ["betrag.svg", "phase.svg", "gruppenlaufzeit.svg", "impulsantwort.svg"] {
        let s = bild(&dir, name);
        assert_eq!((zuege(&s, BLAU), zuege(&s, ORANGE)), (1, 1), "{name}");
        // Die zweite Linie ist gestrichelt, damit sie auch ohne Farbe zu unterscheiden ist
        assert!(zeilen(&s, "<polyline", ORANGE)[0].contains("stroke-dasharray"), "{name}");
        let t = texte(&s);
        assert!(t.iter().any(|x| x == "Prüfgerät Glocke") && t.iter().any(|x| x == "Sollkurve aus der Formel"), "{name}: Legende {t:?}");
    }
    let s = bild(&dir, "abweichung.svg");
    assert!(s.contains("height=\"640\""));
    assert_eq!(zuege(&s, VIOLETT), 2); // Betrag und Phase
    let t = texte(&s);
    assert!(t.iter().any(|x| x == "Differenz: Prüfgerät Glocke − Sollkurve aus der Formel"), "{t:?}");
    // Fein aufgelöste Achse: Striche im Tausendstel-dB-Bereich
    assert!(t.iter().any(|x| x == "0,0005" || x == "0,001" || x == "0,0010"), "{t:?}");
}

#[test]
fn sperrbereich_wird_abgeschnitten_und_flache_kurven_bleiben_lesbar() {
    let dir = ordner("achsen");
    let hochpass = [muster::hochpass(2000.0, 0.541_196_1), muster::hochpass(2000.0, 1.306_563)];
    let (a, e) = muster::impulsfall("hochpass", kandidat("Hochpass", "", &[]), &hochpass, 0, LAENGE, true);
    ausgabe::fall_schreiben(&dir.join("hochpass"), &a, &e).unwrap();
    let Ergebnis::Frequenzgang(f) = &e else { unreachable!() };
    assert!(f.betrag_db.iter().any(|b| *b < -150.0), "der Musterfall soll tief sperren");
    let t = texte(&bild(&dir.join("hochpass"), "betrag.svg"));
    assert!(t.iter().any(|x| x == "−80") && t.iter().any(|x| x == "0"), "{t:?}");
    assert!(!t.iter().any(|x| x == "−120" || x == "−150" || x == "−200"), "{t:?}");

    // Durchleitung: exakt 0 dB. Die Achse zeigt etwa ±0,5 dB, nicht ±50.
    let (a, e) = muster::impulsfall("durch", kandidat("Durchleitung", "echo", &[]), &[], 0, LAENGE, true);
    ausgabe::fall_schreiben(&dir.join("durch"), &a, &e).unwrap();
    let s = bild(&dir.join("durch"), "betrag.svg");
    let t = texte(&s);
    assert!(t.iter().any(|x| x == "0,4" || x == "0,5"), "{t:?}");
    assert!(!t.iter().any(|x| x == "10" || x == "−10" || x == "5"), "{t:?}");
    // Die Linie liegt in der Mitte des Felds
    let p = punkte(&s, BLAU);
    assert!(p.iter().all(|q| (q.1 - p[0].1).abs() < 0.01) && (p[0].1 - 205.0).abs() < 20.0, "{:?}", p[0]);
    // Kurzer Impuls: Stiele statt Linie
    let s = bild(&dir.join("durch"), "impulsantwort.svg");
    assert!(striche(&s, BLAU) >= 32, "{} Stiele", striche(&s, BLAU));
    alle_bilder(&dir.join("durch"));
}

#[test]
fn obertoene_als_stiele_alias_in_anderer_farbe() {
    let dir = ordner("obertoene");
    let pegel = |db: f64| 10f64.powf(db / 20.0);
    // 1 kHz bei drei Pegeln: THD über dem Pegel
    let toene: Vec<(usize, f64)> = [-24.0, -12.0, 0.0].iter().map(|p| (85, pegel(*p))).collect();
    let (a, e) = muster::obertonfall("tanh", kandidat("Verzerrer tanh", "", &[]), 4096, &toene, |x| (2.0 * x).tanh(), true);
    ausgabe::fall_schreiben(&dir.join("pegel"), &a, &e).unwrap();
    assert_eq!(alle_bilder(&dir.join("pegel")), ["spektrum_01.svg", "spektrum_02.svg", "spektrum_03.svg", "thd.svg"]);
    let Ergebnis::Harmonische(h) = &e else { unreachable!() };

    let s = bild(&dir.join("pegel"), "spektrum_03.svg");
    let t = texte(&s);
    for wort in ["Pegel in dBFS", "Frequenz in Hz", "Grundton", "Grundton und Obertöne", "3", "5", "Zahlen: Ordnung"] {
        assert!(t.iter().any(|x| x == wort), "{wort} fehlt in {t:?}");
    }
    assert!(t[0].starts_with("Spektrum, Ton 3 (996 Hz, 0,0 dBFS)"), "{}", t[0]);
    // Ein Stiel je Oberton über dem unteren Rand, dazu der Grundton und der Stiel in der Legende
    let sichtbar = h.toene[2].harmonische.iter().filter(|o| o.pegel_dbfs > -200.0).count();
    assert!(sichtbar >= 5);
    assert_eq!(striche(&s, BLAU), sichtbar + 2, "blaue Stiele");

    let s = bild(&dir.join("pegel"), "thd.svg");
    assert_eq!((zuege(&s, BLAU), zuege(&s, ORANGE)), (1, 1));
    let t = texte(&s);
    assert!(t.iter().any(|x| x == "Eingangspegel in dBFS") && t.iter().any(|x| x.starts_with("THD und THD+N über dem Eingangspegel")), "{t:?}");

    // 10 kHz: fast alles faltet zurück
    let (a, e) = muster::obertonfall("alias", kandidat("Verzerrer tanh", "", &[]), 4096, &[(853, pegel(-6.0))], |x| (2.0 * x).tanh(), true);
    ausgabe::fall_schreiben(&dir.join("alias"), &a, &e).unwrap();
    assert_eq!(alle_bilder(&dir.join("alias")), ["spektrum_01.svg"]); // ein Ton: kein THD-Bild
    let Ergebnis::Harmonische(h) = &e else { unreachable!() };
    let s = bild(&dir.join("alias"), "spektrum_01.svg");
    let alias_sichtbar = h.toene[0].alias.iter().filter(|x| x.pegel_dbfs > -200.0).count();
    assert!(alias_sichtbar >= 3);
    assert_eq!(striche(&s, ORANGE), alias_sichtbar + 1, "orange Stiele");
    assert!(texte(&s).iter().any(|x| x == "Alias-Anteile"));

    // Mehrere Frequenzen bei einem Pegel: THD über der Frequenz
    let toene: Vec<(usize, f64)> = [9, 85, 427].iter().map(|k| (*k, pegel(-6.0))).collect();
    let (a, e) = muster::obertonfall("frequenz", kandidat("Verzerrer tanh", "", &[]), 4096, &toene, |x| (2.0 * x).tanh(), true);
    ausgabe::fall_schreiben(&dir.join("frequenz"), &a, &e).unwrap();
    let t = texte(&bild(&dir.join("frequenz"), "thd.svg"));
    assert!(t.iter().any(|x| x.starts_with("THD und THD+N über der Frequenz")) && t.iter().any(|x| x == "Frequenz in Hz"), "{t:?}");
    // Frequenzen und Pegel gemischt: eine Farbe je Frequenz
    let toene: Vec<(usize, f64)> = [9, 85, 427].iter().flat_map(|k| [-12.0, 0.0].map(|p| (*k, pegel(p)))).collect();
    let (a, e) = muster::obertonfall("raster", kandidat("Verzerrer tanh", "", &[]), 4096, &toene, |x| (2.0 * x).tanh(), true);
    ausgabe::fall_schreiben(&dir.join("raster"), &a, &e).unwrap();
    let s = bild(&dir.join("raster"), "thd.svg");
    assert_eq!((zuege(&s, BLAU), zuege(&s, ORANGE), zuege(&s, "#00b894")), (2, 2, 2));
    assert_eq!(alle_bilder(&dir.join("raster")).len(), 7);
}

#[test]
fn kennlinie_mit_diagonale_und_modell() {
    let dir = ordner("kennlinie");
    let (a, e) = muster::kennlinienfall("kennlinie", "OSYNTH Kompressor", KOMPRESSOR, 0.02, true);
    ausgabe::fall_schreiben(&dir, &a, &e).unwrap();
    assert_eq!(alle_bilder(&dir), ["kennlinie.svg", "verstaerkung.svg"]);
    for (name, y_achse) in [("kennlinie.svg", "Ausgangspegel in dBFS"), ("verstaerkung.svg", "Verstärkung in dB")] {
        let s = bild(&dir, name);
        // gemessen (blau), Diagonale (grau), Modell (dünn, dunkel)
        assert_eq!((zuege(&s, BLAU), zuege(&s, GRAU), zuege(&s, TINTE)), (1, 1, 1), "{name}");
        assert!(zeilen(&s, "<polyline", TINTE)[0].contains("stroke-width=\"1.00\""), "{name}: Modell dünn");
        assert_eq!(zeilen(&s, "<circle", BLAU).len(), 31, "{name}: ein Punkt je Pegel");
        let t = texte(&s);
        for wort in ["Eingangspegel in dBFS", y_achse, "gemessen", "angepasstes Modell", "ohne Bearbeitung"] {
            assert!(t.iter().any(|x| x == wort), "{name}: {wort} fehlt in {t:?}");
        }
    }
    // Die Diagonale der Kennlinie steigt, die der Verstärkung liegt waagerecht bei 0 dB
    let d = punkte(&bild(&dir, "kennlinie.svg"), GRAU);
    assert!(d[0].1 > d[1].1 + 100.0);
    let d = punkte(&bild(&dir, "verstaerkung.svg"), GRAU);
    assert_eq!(d[0].1, d[1].1);

    // Mit Bezug: zweite Linie, eigenes Bild der Abweichung, kein Modell mehr
    let (_, soll) = muster::kennlinienfall("soll", "Soll", KOMPRESSOR, 0.0, true);
    let dir = ordner("kennlinie-bezug");
    ausgabe::fall_schreiben_mit_bezug(&dir, &a, &e, Some(("Kennlinie aus der Formel", &soll))).unwrap();
    assert_eq!(alle_bilder(&dir), ["abweichung.svg", "kennlinie.svg", "verstaerkung.svg"]);
    let s = bild(&dir, "kennlinie.svg");
    assert_eq!((zuege(&s, BLAU), zuege(&s, ORANGE), zuege(&s, TINTE)), (1, 1, 0));
    let s = bild(&dir, "abweichung.svg");
    assert_eq!(zuege(&s, VIOLETT), 1);
    // Die Abweichung von ±0,02 dB füllt das Feld: Achse in Hundertstel dB
    assert!(texte(&s).iter().any(|x| x == "0,02"), "{:?}", texte(&s));
}

#[test]
fn zeitverhalten_mit_spruengen_und_63_prozent_punkten() {
    let dir = ordner("zeitverhalten");
    let (a, e) = muster::sprungfall("sprung", "OSYNTH Kompressor", KOMPRESSOR);
    ausgabe::fall_schreiben(&dir, &a, &e).unwrap();
    assert_eq!(alle_bilder(&dir), ["sprung_01.svg", "sprung_02.svg", "verlauf.svg"]);
    let s = bild(&dir, "verlauf.svg");
    assert_eq!(zuege(&s, BLAU), 1);
    // zwei Sprünge als senkrechte Linien, dazu der Strich in der Legende
    assert_eq!(striche(&s, GRAU), 3);
    // zwei 63-%-Punkte, dazu der Punkt in der Legende
    assert_eq!(zeilen(&s, "<circle", BLAU).len(), 3);
    let t = texte(&s);
    for wort in ["Zeit in s", "Verstärkung in dB", "63 % nach 10,0 ms", "63 % nach 100,0 ms", "Pegelsprung am Eingang", "63 % der Änderung erreicht"] {
        assert!(t.iter().any(|x| x == wort), "{wort} fehlt in {t:?}");
    }
    // Der lange Verlauf ist ausgedünnt, die Datei bleibt klein
    assert!(s.len() < 200_000, "{} Bytes", s.len());

    let s = bild(&dir, "sprung_01.svg");
    let t = texte(&s);
    assert!(t[0].starts_with("Sprung 1 (−30,0 → −6,0 dBFS)"), "{}", t[0]);
    assert!(t.iter().any(|x| x == "Zeit nach dem Sprung in ms") && t.iter().any(|x| x == "63 % nach 10,0 ms") && t.iter().any(|x| x == "Endwert"), "{t:?}");
}

#[test]
fn vergleich_zeigt_beide_kurven_und_die_differenz() {
    let dir = ordner("vergleich");
    // Namen mit Zeichen, die in XML maskiert werden müssen
    let (a_a, a_e) = muster::glockenfall("a", "Original <Pro-Q> & Co.", 1000.0, 6.0, LAENGE);
    let (b_a, b_e) = muster::glockenfall("b", "Nachbau \"EQ\"", 1000.0, 6.5, LAENGE);
    ausgabe::vergleich_schreiben(&dir.join("f"), &messdatei(&a_a, &a_e), &messdatei(&b_a, &b_e)).unwrap();
    assert_eq!(alle_bilder(&dir.join("f")), ["betrag.svg", "gruppenlaufzeit.svg", "phase.svg"]);
    for name in ["betrag.svg", "phase.svg"] {
        let s = bild(&dir.join("f"), name);
        assert!(s.contains("height=\"640\""), "{name}: zwei Felder");
        assert_eq!((zuege(&s, BLAU), zuege(&s, ORANGE), zuege(&s, VIOLETT)), (1, 1, 1), "{name}");
        let t = texte(&s);
        for wort in ["Original <Pro-Q> & Co.", "Nachbau \"EQ\"", "Differenz: Nachbau \"EQ\" − Original <Pro-Q> & Co.", "Frequenz in Hz"] {
            assert!(t.iter().any(|x| x.replace("&quot;", "\"") == wort), "{name}: {wort} fehlt in {t:?}");
        }
    }
    // Differenz im Betrag: Spitze bei 1 kHz, im unteren Feld
    let s = bild(&dir.join("f"), "betrag.svg");
    let p = punkte(&s, VIOLETT);
    let spitze = p.iter().copied().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    assert!((spitze.0 - x_von_frequenz(1000.0)).abs() < 8.0 && spitze.1 > 360.0, "{spitze:?}");
    assert!(texte(&s).iter().any(|x| x == "Differenz in dB") && texte(&s).iter().any(|x| x == "0,4"), "{:?}", texte(&s));

    // Die anderen Arten
    let pegel = |db: f64| 10f64.powf(db / 20.0);
    let toene: Vec<(usize, f64)> = [-12.0, 0.0].iter().map(|p| (85, pegel(*p))).collect();
    let (a_a, a_e) = muster::obertonfall("a", kandidat("Original", "", &[]), 4096, &toene, |x| (2.0 * x).tanh(), true);
    let (b_a, b_e) = muster::obertonfall("b", kandidat("Nachbau", "", &[]), 4096, &toene, |x| (2.2 * x).tanh() + 0.004 * x * x, true);
    ausgabe::vergleich_schreiben(&dir.join("h"), &messdatei(&a_a, &a_e), &messdatei(&b_a, &b_e)).unwrap();
    assert_eq!(alle_bilder(&dir.join("h")), ["spektrum_01.svg", "spektrum_02.svg", "thd.svg"]);
    let s = bild(&dir.join("h"), "spektrum_02.svg");
    assert!(striche(&s, BLAU) > 5 && striche(&s, ORANGE) > 5 && striche(&s, VIOLETT) > 5);
    assert!(texte(&s).iter().any(|x| x == "Differenz in dB"));

    let nachbau = muster::Kompressor { schwelle_db: -19.0, ratio: 3.6, attack_s: 0.013, ..KOMPRESSOR };
    let (a_a, a_e) = muster::kennlinienfall("a", "Original", KOMPRESSOR, 0.0, true);
    let (b_a, b_e) = muster::kennlinienfall("b", "Nachbau", nachbau, 0.0, true);
    ausgabe::vergleich_schreiben(&dir.join("k"), &messdatei(&a_a, &a_e), &messdatei(&b_a, &b_e)).unwrap();
    assert_eq!(alle_bilder(&dir.join("k")), ["kennlinie.svg", "verstaerkung.svg"]);
    let s = bild(&dir.join("k"), "kennlinie.svg");
    assert_eq!((zuege(&s, BLAU), zuege(&s, ORANGE), zuege(&s, VIOLETT), zuege(&s, GRAU)), (1, 1, 1, 1));

    let (a_a, a_e) = muster::sprungfall("a", "Original", KOMPRESSOR);
    let (b_a, b_e) = muster::sprungfall("b", "Nachbau", nachbau);
    ausgabe::vergleich_schreiben(&dir.join("z"), &messdatei(&a_a, &a_e), &messdatei(&b_a, &b_e)).unwrap();
    assert_eq!(alle_bilder(&dir.join("z")), ["sprung_01.svg", "sprung_02.svg", "verlauf.svg"]);
    let s = bild(&dir.join("z"), "verlauf.svg");
    assert_eq!((zuege(&s, BLAU), zuege(&s, ORANGE), zuege(&s, VIOLETT)), (1, 1, 1));
    assert!(texte(&s).iter().any(|x| x == "63 % nach 13,0 ms"), "{:?}", texte(&s));
}

fn ton(bin: u32, pegel: f64) -> Ton {
    Ton {
        bin,
        frequenz_hz: bin as f64 * 48_000.0 / 4096.0,
        pegel_ein_dbfs: pegel,
        grundton_dbfs: pegel,
        grundton_phase_grad: 0.0,
        verstaerkung_db: 0.0,
        dc_dbfs: -400.0,
        thd_db: -400.0,
        thd_n_db: -400.0,
        rest_db: -400.0,
        alias_db: -400.0,
        harmonische: Vec::new(),
        alias: Vec::new(),
        spitzen: Vec::new(),
    }
}

fn sprung(zeit_s: f64, delta: f64) -> Sprung {
    Sprung {
        zeit_s,
        von_dbfs: -30.0,
        nach_dbfs: -6.0,
        g_start_db: 0.0,
        g_ende_db: delta,
        t63_s: None,
        t10_90_s: None,
        tau_s: None,
        tau_r2: None,
        ueberschwingen_db: 0.0,
    }
}

#[test]
fn leere_und_sehr_kleine_ergebnisse_stuerzen_nicht_ab() {
    let dir = ordner("klein");
    let plan_ton = |n: usize| Plan::Ton {
        fenster: 4096,
        segmente: (0..n).map(|i| TonSegment { start: i * 8192, einschwingen: 4096, bin: 85, amplitude: 0.5, blende: 64 }).collect(),
    };
    let plan_kenn = |n: usize| Plan::Kennlinie {
        periode: 48,
        segmente: (0..n).map(|i| PegelSegment { start: i * 192, einschwingen: 96, fenster: 96, amplitude: 0.1 }).collect(),
    };
    let plan_sprung = |n: usize| Plan::Sprung { periode: 48, abschnitte: (0..n).map(|i| Abschnitt { start: i * 480, laenge: 480, amplitude: 0.1 }).collect() };
    let sweep = Plan::Sweep { vorlauf: 0, dauer: 48_000, f_start: 10.0, f_ende: 24_000.0, amplitude: 0.5, blende: 480, nachlauf: 4800 };
    let impuls = Plan::Impuls { vorlauf: 0, hoehe: 1.0, laenge: 16 };
    let frequenzgang = |verfahren: &str, bin: Vec<u32>, betrag: Vec<f64>, impulsantwort: Vec<f64>| Frequenzgang {
        verfahren: verfahren.into(),
        fft_laenge: 4096,
        frequenz_hz: bin.iter().map(|b| *b as f64 * 48_000.0 / 4096.0).collect(),
        phase_grad: vec![0.0; bin.len()],
        gruppenlaufzeit_samples: vec![0.0; bin.len()],
        bin,
        betrag_db: betrag,
        latenz_bezug: 0,
        latenz_spitze: None,
        abkling_db: None,
        rechts_abweichung_dbfs: -400.0,
        impulsantwort,
        neutral: None,
    };
    let kennlinie = |punkte: Vec<KennPunkt>| Kennlinie { periode: 48, frequenz_hz: 1000.0, punkte, anpassung: None, rechts_abweichung_dbfs: -400.0 };
    let punkt = |ein: f64| KennPunkt { ein_dbfs: ein, aus_dbfs: ein, verstaerkung_db: 0.0, drift_db: 0.0 };
    let zeit = |verlauf: Verlauf, spruenge: Vec<Sprung>| Zeitverhalten {
        periode: 48,
        frequenz_hz: 1000.0,
        verfahren: "punktweise".into(),
        streuung_db: 0.0,
        verlauf,
        spruenge,
        rechts_abweichung_dbfs: -400.0,
    };

    let faelle: Vec<(&str, Plan, Ergebnis)> = vec![
        ("sweep-leer", sweep.clone(), Ergebnis::Frequenzgang(frequenzgang("sweep", vec![], vec![], vec![]))),
        ("sweep-ein-punkt", sweep.clone(), Ergebnis::Frequenzgang(frequenzgang("sweep", vec![85], vec![-3.0], vec![]))),
        ("sweep-stille", sweep.clone(), Ergebnis::Frequenzgang(frequenzgang("sweep", vec![2, 85, 853], vec![-400.0; 3], vec![]))),
        ("sweep-ausserhalb", sweep, Ergebnis::Frequenzgang(frequenzgang("sweep", vec![1], vec![0.0], vec![]))),
        ("impuls-kurz", impuls.clone(), Ergebnis::Frequenzgang(frequenzgang("impuls", vec![2, 85, 853], vec![0.0, 1.0, -2.0], vec![1.0, -0.5, 0.25]))),
        ("impuls-null", impuls, Ergebnis::Frequenzgang(frequenzgang("impuls", vec![85], vec![-400.0], vec![0.0; 8]))),
        ("ton-keiner", plan_ton(0), Ergebnis::Harmonische(Harmonische { fenster: 4096, toene: vec![], rechts_abweichung_dbfs: -400.0 })),
        ("ton-ohne-obertoene", plan_ton(1), Ergebnis::Harmonische(Harmonische { fenster: 4096, toene: vec![ton(85, -6.0)], rechts_abweichung_dbfs: -400.0 })),
        (
            "ton-stille",
            plan_ton(2),
            Ergebnis::Harmonische(Harmonische { fenster: 4096, toene: vec![ton(85, -400.0), ton(85, -400.0)], rechts_abweichung_dbfs: -400.0 }),
        ),
        ("ton-punkt-null", plan_ton(1), Ergebnis::Harmonische(Harmonische { fenster: 4096, toene: vec![ton(0, -6.0)], rechts_abweichung_dbfs: -400.0 })),
        ("kennlinie-leer", plan_kenn(0), Ergebnis::Kennlinie(kennlinie(vec![]))),
        ("kennlinie-ein-punkt", plan_kenn(1), Ergebnis::Kennlinie(kennlinie(vec![punkt(-20.0)]))),
        ("kennlinie-ohne-anpassung", plan_kenn(3), Ergebnis::Kennlinie(kennlinie(vec![punkt(-40.0), punkt(-20.0), punkt(0.0)]))),
        (
            "kennlinie-stille",
            plan_kenn(2),
            Ergebnis::Kennlinie(kennlinie(vec![KennPunkt { ein_dbfs: -20.0, aus_dbfs: -400.0, verstaerkung_db: -380.0, drift_db: 0.0 }, punkt(-10.0)])),
        ),
        (
            "kennlinie-riesig",
            plan_kenn(2),
            Ergebnis::Kennlinie(kennlinie(vec![
                KennPunkt { ein_dbfs: -1e300, aus_dbfs: -1e308, verstaerkung_db: 0.0, drift_db: 0.0 },
                KennPunkt { ein_dbfs: 1e300, aus_dbfs: 1e308, verstaerkung_db: 0.0, drift_db: 0.0 },
            ])),
        ),
        (
            "impuls-riesig",
            Plan::Impuls { vorlauf: 0, hoehe: 1.0, laenge: 16 },
            Ergebnis::Frequenzgang(Frequenzgang {
                phase_grad: vec![1e300, -1e300, 0.0],
                gruppenlaufzeit_samples: vec![-1e308, 1e308, 0.0],
                ..frequenzgang("impuls", vec![2, 85, 853], vec![1e308, -1e308, 0.0], vec![1e308, -1e308, 1e-320])
            }),
        ),
        (
            "sprung-riesig",
            plan_sprung(2),
            Ergebnis::Zeitverhalten(zeit(
                Verlauf { zeit_s: vec![0.0, 1e300], verstaerkung_db: vec![-1e308, 1e308] },
                vec![Sprung { t63_s: Some(1e300), ..sprung(1e299, 1e308) }],
            )),
        ),
        ("sprung-leer", plan_sprung(0), Ergebnis::Zeitverhalten(zeit(Verlauf::default(), vec![]))),
        (
            "sprung-ohne-zeiten",
            plan_sprung(2),
            Ergebnis::Zeitverhalten(zeit(Verlauf { zeit_s: vec![0.001, 0.002, 0.003], verstaerkung_db: vec![0.0, 0.0, 0.01] }, vec![sprung(0.01, 0.01)])),
        ),
        ("sprung-ohne-verlauf", plan_sprung(2), Ergebnis::Zeitverhalten(zeit(Verlauf::default(), vec![Sprung { t63_s: Some(0.01), ..sprung(0.01, -6.0) }]))),
        (
            "sprung-ein-punkt",
            plan_sprung(2),
            Ergebnis::Zeitverhalten(zeit(
                Verlauf { zeit_s: vec![0.01], verstaerkung_db: vec![-400.0] },
                vec![Sprung { t63_s: Some(0.0), ..sprung(0.01, -6.0) }],
            )),
        ),
    ];
    for (name, plan, e) in &faelle {
        let a = muster::aufnahme(name, "Kleiner Fall", plan.clone(), 64);
        let hier = dir.join(name);
        ausgabe::fall_schreiben(&hier, &a, e).unwrap_or_else(|f| panic!("{name}: {f}"));
        alle_bilder(&hier);
        assert_eq!(ausgabe::messdatei_lesen(&hier).unwrap(), messdatei(&a, e), "{name}");
        assert!(std::fs::read_to_string(hier.join("bericht.md")).unwrap().starts_with("# Kleiner Fall: "), "{name}");

        // gegen sich selbst als Bezug und als Vergleich
        let bezug = dir.join(format!("{name}-bezug"));
        match ausgabe::fall_schreiben_mit_bezug(&bezug, &a, e, Some(("Bezug", e))) {
            Ok(()) => {
                alle_bilder(&bezug);
                let v = ausgabe::vergleich_schreiben(&dir.join(format!("{name}-vergleich")), &messdatei(&a, e), &messdatei(&a, e))
                    .unwrap_or_else(|f| panic!("{name}: {f}"));
                assert!(v.kennzahlen.iter().all(|k| k.wert == 0.0), "{name}: {:?}", v.kennzahlen);
                alle_bilder(&dir.join(format!("{name}-vergleich")));
            }
            // Ohne einen einzigen Punkt gibt es nichts zu vergleichen; das ist ein Fehler mit Text.
            Err(f) => assert!(f.contains("Vergleich nicht möglich") && name.ends_with("leer"), "{name}: {f}"),
        }
    }
    assert_eq!(ausgabe::uebersicht_schreiben(&dir, "Kleine Fälle", "").unwrap(), faelle.len() * 2 - 1);
}
