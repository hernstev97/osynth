//! Hilfen für lange Messreihen: Übersicht über einen Ordnerbaum und SHA-256 aller Dateien.
use super::bericht::{art_name, kurzfassung, kurzfassung_vergleich, warnungen};
use super::zahl::md;
use crate::ergebnis::{Messdatei, Vergleich};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

/// Alle Dateien unter `ordner`, relativer Pfad mit „/“ → voller Pfad, sortiert.
fn dateien(ordner: &Path) -> Result<BTreeMap<String, std::path::PathBuf>, String> {
    fn gehen(wurzel: &Path, hier: &Path, aus: &mut BTreeMap<String, std::path::PathBuf>) -> Result<(), String> {
        let fehler = |e: std::io::Error| format!("{}: {e}", hier.display());
        for eintrag in std::fs::read_dir(hier).map_err(fehler)? {
            let eintrag = eintrag.map_err(fehler)?;
            let pfad = eintrag.path();
            if eintrag.file_type().map_err(fehler)?.is_dir() {
                gehen(wurzel, &pfad, aus)?;
            } else {
                let relativ = pfad.strip_prefix(wurzel).map_err(|e| format!("{}: {e}", pfad.display()))?;
                let name: Vec<String> = relativ.components().map(|k| k.as_os_str().to_string_lossy().into_owned()).collect();
                aus.insert(name.join("/"), pfad);
            }
        }
        Ok(())
    }
    let mut aus = BTreeMap::new();
    gehen(ordner, ordner, &mut aus)?;
    Ok(aus)
}

/// SHA-256 jeder Datei im Baum unter `ordner`: relativer Pfad (mit „/“) → Hash in Hex.
/// Dateien, deren Name in `ausnahmen` steht (z. B. `leistung.json`), fehlen in der Liste, egal
/// in welchem Unterordner sie liegen. Zwei Läufe sind bitgleich, wenn ihre Listen gleich sind.
///
/// Fehler, wenn der Ordner fehlt oder eine Datei sich nicht lesen lässt. Eine stille Lücke
/// würde zwei Läufe gleich aussehen lassen, die es nicht sind.
pub fn hashes(ordner: &Path, ausnahmen: &[&str]) -> Result<BTreeMap<String, String>, String> {
    let mut aus = BTreeMap::new();
    for (name, pfad) in dateien(ordner)? {
        let dateiname = name.rsplit('/').next().unwrap_or(&name);
        if ausnahmen.contains(&dateiname) {
            continue;
        }
        let inhalt = std::fs::read(&pfad).map_err(|e| format!("{}: {e}", pfad.display()))?;
        let hash = Sha256::digest(&inhalt);
        let mut hex = String::with_capacity(64);
        for byte in hash {
            let _ = write!(hex, "{byte:02x}");
        }
        aus.insert(name, hex);
    }
    Ok(aus)
}

fn ordner_von(name: &str) -> &str {
    name.rsplit_once('/').map(|(o, _)| o).unwrap_or("")
}

fn verweis(ordner: &str, datei: &str) -> String {
    let ziel = if ordner.is_empty() { datei.to_string() } else { format!("{ordner}/{datei}") };
    let text = if ordner.is_empty() { "." } else { ordner };
    format!("[{}](<{ziel}>)", md(text))
}

/// Übersicht über alle Fälle und Vergleiche im Baum unter `ordner` als `uebersicht.md` in
/// `ordner` schreiben: je Fall (Ordner mit `daten.json`) eine Zeile mit Art, Kandidat, zwei bis
/// drei Kennzahlen, Zahl der Warnungen und Verweis auf den Bericht; je Vergleich (Ordner mit
/// `vergleich.json`) eine Zeile mit der größten Abweichung. Sortiert nach dem Pfad.
/// Liefert die Zahl der Fälle.
pub fn uebersicht_schreiben(ordner: &Path, titel: &str, einleitung: &str) -> Result<usize, String> {
    let baum = dateien(ordner)?;
    let mut s = format!("# {}\n\n", titel.trim());
    if !einleitung.trim().is_empty() {
        let _ = writeln!(s, "{}\n", einleitung.trim());
    }

    let mut faelle = 0usize;
    let mut warnungen_gesamt = 0usize;
    // Nach Ordnern sortieren, Stufe für Stufe: „a“ steht vor „a-b“, und beide vor „b“.
    let sortiert = |datei: &str| -> Vec<(Vec<&str>, &String, &std::path::PathBuf)> {
        let mut liste: Vec<_> =
            baum.iter().filter(|(n, _)| n.rsplit('/').next() == Some(datei)).map(|(n, p)| (ordner_von(n).split('/').collect::<Vec<&str>>(), n, p)).collect();
        liste.sort();
        liste
    };
    let mut zeilen = String::new();
    for (_, name, pfad) in sortiert("daten.json") {
        let text = std::fs::read_to_string(pfad).map_err(|e| format!("{}: {e}", pfad.display()))?;
        let m: Messdatei = super::json::lesen(&text).map_err(|e| format!("{}: {e}", pfad.display()))?;
        let warn = warnungen(&m.ergebnis).len();
        faelle += 1;
        warnungen_gesamt += warn;
        let _ = writeln!(
            zeilen,
            "| {} | {} | {} | {} | {} |",
            verweis(ordner_von(name), "bericht.md"),
            art_name(&m.ergebnis),
            md(&m.fall.kandidat.name),
            md(&kurzfassung(&m.ergebnis)),
            if warn == 0 { "–".to_string() } else { warn.to_string() }
        );
    }
    let _ = writeln!(s, "## Fälle\n");
    if faelle == 0 {
        s.push_str("Keine Fälle gefunden.\n\n");
    } else {
        let _ = writeln!(s, "{faelle} Fälle, {warnungen_gesamt} Warnungen.\n");
        s.push_str("| Fall | Art | Kandidat | Kennzahlen | Warnungen |\n|---|---|---|---|---:|\n");
        s.push_str(&zeilen);
        s.push('\n');
    }

    let mut zeilen = String::new();
    for (_, name, pfad) in sortiert("vergleich.json") {
        let text = std::fs::read_to_string(pfad).map_err(|e| format!("{}: {e}", pfad.display()))?;
        let v: Vergleich = super::json::lesen(&text).map_err(|e| format!("{}: {e}", pfad.display()))?;
        let _ =
            writeln!(zeilen, "| {} | {} | {} | {} |", verweis(ordner_von(name), "vergleich.md"), md(&v.name_a), md(&v.name_b), md(&kurzfassung_vergleich(&v)));
    }
    if !zeilen.is_empty() {
        s.push_str("## Vergleiche\n\n| Vergleich | A | B | Ergebnis |\n|---|---|---|---|\n");
        s.push_str(&zeilen);
        s.push('\n');
    }
    s.truncate(s.trim_end().len());
    s.push('\n');
    let ziel = ordner.join("uebersicht.md");
    std::fs::write(&ziel, s).map_err(|e| format!("{}: {e}", ziel.display()))?;
    Ok(faelle)
}
