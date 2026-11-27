//! Deutsche Zahlen- und Zeitformate für die Klartext-Ausgabe.

use chrono::{DateTime, FixedOffset};

const MINUS: char = '\u{2212}';

/// Zahl mit fester Anzahl Nachkommastellen, deutschem Komma und echtem Minuszeichen.
pub fn zahl(wert: f64, nachkomma: usize) -> String {
    let s = format!("{:.*}", nachkomma, wert.abs()).replace('.', ",");
    // „−0,0“ vermeiden
    let ist_null = s.chars().all(|c| c == '0' || c == ',');
    if wert < 0.0 && !ist_null {
        format!("{MINUS}{s}")
    } else {
        s
    }
}

/// Zahl ohne überflüssige Nachkommastellen (120 statt 120,00; 122,5 bleibt).
pub fn zahl_kurz(wert: f64) -> String {
    let s = zahl(wert, 2);
    if s.contains(',') {
        s.trim_end_matches('0').trim_end_matches(',').to_string()
    } else {
        s
    }
}

/// Lautstärke: „−6,0 dB“, „+1,5 dB“, „0,0 dB“.
pub fn db(wert: f64) -> String {
    let s = zahl(wert, 1);
    if wert > 0.0 && s != "0,0" {
        format!("+{s} dB")
    } else {
        format!("{s} dB")
    }
}

/// Panorama von −1 (links) bis +1 (rechts): „Mitte“, „30 % rechts“.
pub fn pan(wert: f64) -> String {
    let prozent = (wert * 100.0).round();
    if prozent == 0.0 {
        "Mitte".into()
    } else if prozent < 0.0 {
        format!("{} % links", -prozent as i64)
    } else {
        format!("{} % rechts", prozent as i64)
    }
}

/// Dateigröße in Dezimal-Einheiten, wie Dateimanager sie zeigen.
pub fn groesse(bytes: u64) -> String {
    let b = bytes as f64;
    if b < 1_000.0 {
        format!("{bytes} Byte")
    } else if b < 1_000_000.0 {
        format!("{} kB", zahl(b / 1e3, 1))
    } else if b < 1_000_000_000.0 {
        format!("{} MB", zahl(b / 1e6, 1))
    } else {
        format!("{} GB", zahl(b / 1e9, 2))
    }
}

pub fn zeit(t: &DateTime<FixedOffset>) -> String {
    t.format("%d.%m.%Y %H:%M").to_string()
}

/// „1–4, 7, 9–10“
pub fn nummernliste(nummern: impl IntoIterator<Item = u32>) -> String {
    let mut v: Vec<u32> = nummern.into_iter().collect();
    v.sort_unstable();
    v.dedup();
    let mut teile = Vec::new();
    let mut i = 0;
    while i < v.len() {
        let start = v[i];
        let mut ende = start;
        while i + 1 < v.len() && v[i + 1] == ende + 1 {
            i += 1;
            ende = v[i];
        }
        teile.push(if start == ende {
            start.to_string()
        } else {
            format!("{start}–{ende}")
        });
        i += 1;
    }
    teile.join(", ")
}

/// „1 Version“ / „3 Versionen“
pub fn anzahl(n: usize, einzahl: &str, mehrzahl: &str) -> String {
    if n == 1 {
        format!("1 {einzahl}")
    } else {
        format!("{n} {mehrzahl}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formate() {
        assert_eq!(db(-6.0), "−6,0 dB");
        assert_eq!(db(-3.5), "−3,5 dB");
        assert_eq!(db(1.5), "+1,5 dB");
        assert_eq!(db(-0.01), "0,0 dB");
        assert_eq!(zahl(0.4, 2), "0,40");
        assert_eq!(zahl_kurz(120.0), "120");
        assert_eq!(zahl_kurz(122.5), "122,5");
        assert_eq!(pan(0.0), "Mitte");
        assert_eq!(pan(-0.3), "30 % links");
        assert_eq!(pan(0.25), "25 % rechts");
        assert_eq!(groesse(1_234_567), "1,2 MB");
        assert_eq!(nummernliste([7, 1, 2, 3, 4, 9, 10]), "1–4, 7, 9–10");
    }
}
