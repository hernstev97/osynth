//! Deutsche Zahlen- und Zeitformate für die Klartext-Ausgabe.

use chrono::{DateTime, Datelike, FixedOffset, Local, NaiveDate};
use osynth_modell::Taktart;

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

/// Zeit für Verlaufslisten, bezogen auf `heute`: „heute 21:14“, „gestern 18:02“,
/// „23.11. 10:00“ (dieses Jahr), sonst „23.11.2025 10:00“.
pub fn zeit_relativ(t: &DateTime<FixedOffset>, heute: NaiveDate) -> String {
    let lokal = t.with_timezone(&Local);
    let tag = lokal.date_naive();
    let uhr = lokal.format("%H:%M");
    if tag == heute {
        format!("heute {uhr}")
    } else if heute.pred_opt() == Some(tag) {
        format!("gestern {uhr}")
    } else if tag.year() == heute.year() {
        format!("{} {uhr}", lokal.format("%d.%m."))
    } else {
        format!("{} {uhr}", lokal.format("%d.%m.%Y"))
    }
}

/// Mit Vorzeichen: „+3“, „−2,5“, „0“.
pub fn vorzeichen(wert: f64) -> String {
    let s = zahl_kurz(wert);
    if wert > 0.0 && s != "0" { format!("+{s}") } else { s }
}

/// Halbtöne: „+3 Halbtöne“, „−1 Halbton“, „0 Halbtöne“.
pub fn halbtoene(wert: f64) -> String {
    let einheit = if (wert.abs() - 1.0).abs() < 1e-9 { "Halbton" } else { "Halbtöne" };
    format!("{} {einheit}", vorzeichen(wert))
}

fn nahe_ganz(x: f64) -> bool {
    (x - x.round()).abs() < 1e-6
}

/// Position im Arrangement (Schläge ab Songanfang) als „Takt 5“ oder „Takt 5, Schlag 3“.
/// Schläge zählen in Einheiten des Nenners (6/8: Achtel).
pub fn takt(schlaege: f64, taktart: Taktart) -> String {
    let spt = taktart.schlaege_pro_takt();
    let einheit = 4.0 / taktart.nenner.max(1) as f64;
    let mut t = (schlaege / spt + 1e-9).floor();
    let mut rest = schlaege - t * spt;
    if rest < 0.0 {
        rest = 0.0;
    }
    let schlag = rest / einheit;
    if schlag > taktart.zaehler as f64 - 1e-6 {
        t += 1.0;
        return format!("Takt {}", zahl_kurz(t + 1.0));
    }
    if schlag.abs() < 1e-6 {
        format!("Takt {}", zahl_kurz(t + 1.0))
    } else {
        format!("Takt {}, Schlag {}", zahl_kurz(t + 1.0), zahl_kurz(schlag + 1.0))
    }
}

/// Zwei Positionen, z. B. „Takt 1 → 5“ (beide auf vollen Takten) oder
/// „Takt 4, Schlag 3 → Takt 5“. `zwischen` ist „ → “ oder „ bis “.
pub fn takte(alt: f64, neu: f64, taktart: Taktart, zwischen: &str) -> String {
    let a = takt(alt, taktart);
    let b = takt(neu, taktart);
    if !a.contains(',') && !b.contains(',') {
        format!("{a}{zwischen}{}", b.trim_start_matches("Takt "))
    } else {
        format!("{a}{zwischen}{b}")
    }
}

/// Länge in Takten, kürzer als ein Takt in Schlägen: „4 Takte“, „1 Takt“, „2,5 Takte“, „3 Schläge“.
pub fn laenge(schlaege: f64, taktart: Taktart) -> String {
    let spt = taktart.schlaege_pro_takt();
    let einheit = 4.0 / taktart.nenner.max(1) as f64;
    let takte = schlaege / spt;
    if takte >= 1.0 - 1e-9 || nahe_ganz(takte) {
        let einheit = if (takte - 1.0).abs() < 1e-9 { "Takt" } else { "Takte" };
        format!("{} {einheit}", zahl_kurz(takte))
    } else {
        let n = schlaege / einheit;
        let einheit = if (n - 1.0).abs() < 1e-9 { "Schlag" } else { "Schläge" };
        format!("{} {einheit}", zahl_kurz(n))
    }
}

/// Zwei Längen: „4 → 8 Takte“ bei gleicher Einheit, sonst „3 Schläge → 2 Takte“.
pub fn laengen(alt: f64, neu: f64, taktart: Taktart) -> String {
    let a = laenge(alt, taktart);
    let b = laenge(neu, taktart);
    let einheit_a = a.split_once(' ').map(|x| x.1).unwrap_or("");
    let einheit_b = b.split_once(' ').map(|x| x.1).unwrap_or("");
    let plural = |e: &str| match e {
        "Takt" => "Takte",
        "Schlag" => "Schläge",
        x => x,
    }
    .to_string();
    if plural(einheit_a) == plural(einheit_b) {
        format!("{} → {b}", a.split_once(' ').map(|x| x.0).unwrap_or(&a))
    } else {
        format!("{a} → {b}")
    }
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
        assert_eq!(vorzeichen(3.0), "+3");
        assert_eq!(vorzeichen(-2.5), "−2,5");
        assert_eq!(halbtoene(-1.0), "−1 Halbton");
        assert_eq!(halbtoene(12.0), "+12 Halbtöne");
    }

    #[test]
    fn takt_texte() {
        let vier = Taktart::default();
        let sechs_acht = Taktart { zaehler: 6, nenner: 8 };
        assert_eq!(takt(0.0, vier), "Takt 1");
        assert_eq!(takt(16.0, vier), "Takt 5");
        assert_eq!(takt(18.0, vier), "Takt 5, Schlag 3");
        assert_eq!(takt(17.5, vier), "Takt 5, Schlag 2,5");
        assert_eq!(takt(3.0, sechs_acht), "Takt 2");
        assert_eq!(takt(4.0, sechs_acht), "Takt 2, Schlag 3");
        assert_eq!(takte(0.0, 16.0, vier, " → "), "Takt 1 → 5");
        assert_eq!(takte(14.0, 16.0, vier, " → "), "Takt 4, Schlag 3 → Takt 5");
        assert_eq!(laenge(16.0, vier), "4 Takte");
        assert_eq!(laenge(4.0, vier), "1 Takt");
        assert_eq!(laenge(10.0, vier), "2,5 Takte");
        assert_eq!(laenge(3.0, vier), "3 Schläge");
        assert_eq!(laenge(1.0, vier), "1 Schlag");
        assert_eq!(laengen(16.0, 32.0, vier), "4 → 8 Takte");
        assert_eq!(laengen(4.0, 8.0, vier), "1 → 2 Takte");
        assert_eq!(laengen(3.0, 8.0, vier), "3 Schläge → 2 Takte");
    }

    #[test]
    fn relative_zeit() {
        use chrono::TimeZone;
        let heute = NaiveDate::from_ymd_opt(2026, 11, 27).unwrap();
        let t = |d: u32, m: u32, y: i32| {
            Local.with_ymd_and_hms(y, m, d, 21, 14, 0).unwrap().fixed_offset()
        };
        assert_eq!(zeit_relativ(&t(27, 11, 2026), heute), "heute 21:14");
        assert_eq!(zeit_relativ(&t(26, 11, 2026), heute), "gestern 21:14");
        assert_eq!(zeit_relativ(&t(3, 2, 2026), heute), "03.02. 21:14");
        assert_eq!(zeit_relativ(&t(3, 2, 2025), heute), "03.02.2025 21:14");
    }
}
