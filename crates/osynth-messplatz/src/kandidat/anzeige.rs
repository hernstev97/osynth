//! Anzeigetexte von Parametern lesen und zu einem Anzeigetext den normierten Wert suchen.
//!
//! Gebraucht von [`super::plugin`] (Ersatz, wenn ein Plugin Text nicht selbst in Werte umrechnet)
//! und von [`super::eigen`] (Zahl mit Einheit lesen).
//!
//! ## Was als Zahl gilt
//! Vorzeichen (`+`, `-`, `−`), Ziffern, Dezimalpunkt oder -komma, danach eine Einheit:
//!
//! | Einheit | Art | Grundeinheit |
//! |---|---|---|
//! | `Hz`, `kHz` | Frequenz | Hz |
//! | `dB` | Pegel | dB |
//! | `µs`, `ms`, `s` | Zeit | ms |
//! | `%` | Anteil | % |
//! | keine | – | die Zahl selbst |
//! | alles andere (`:1`, `dB/oct`, `st`) | eigene Art je Schreibweise | die Zahl selbst |
//!
//! Eine Zahl ohne Einheit passt zu jeder Art und zählt in deren Grundeinheit: „1000“ trifft die
//! Anzeige „1.00 kHz“, „250“ die Anzeige „0.25 s“.
//!
//! Zeigt ein stufenloser Parameter an einem Ende ein Wort („Brickwall“, „Auto“, „-INF dB“), findet
//! [`wert_suchen`] dieses Wort am Ende und sucht Zahlen nur in dem Stück, das Zahlen zeigt.
//!
//! ## Auflösung
//! Eine Anzeige mit zwei Nachkommastellen steht für alle Werte, die auf diesen Text runden.
//! [`wert_suchen`] sucht deshalb per Bisektion die beiden Stellen, an denen die Anzeige unter
//! bzw. über das Ziel wechselt. Dort ist der wahre Wert bekannt (die Rundungsgrenze); dazwischen
//! teilt es linear. Bei „6.00 dB“ ergibt das die Mitte des Bereichs, der „6.00 dB“ zeigt, bei
//! einem Ziel mit mehr Stellen als die Anzeige den passenden Anteil. Angenommen wird, dass die
//! Anzeige rundet (nicht abschneidet) und mit dem normierten Wert monoton läuft.

/// Art der Einheit einer Anzeige.
#[derive(Clone, Debug, PartialEq)]
pub enum Einheit {
    Keine,
    Hz,
    Db,
    Ms,
    Prozent,
    /// unbekannte Einheit, klein geschrieben und ohne Leerzeichen
    Andere(String),
}

/// Eine Zahl aus einer Anzeige.
#[derive(Clone, Debug, PartialEq)]
pub struct Zahl {
    /// Wert in der Grundeinheit (Hz, dB, ms, %), sonst die Zahl, wie sie dasteht
    pub wert: f64,
    /// Wert einer Einheit der letzten angezeigten Stelle, in der Grundeinheit
    pub aufloesung: f64,
    pub einheit: Einheit,
}

impl Zahl {
    /// Passt die Einheit zu `andere`? Eine Zahl ohne Einheit passt zu allem.
    pub fn vertraeglich(&self, andere: &Zahl) -> bool {
        self.einheit == Einheit::Keine || andere.einheit == Einheit::Keine || self.einheit == andere.einheit
    }
}

/// Text für den Vergleich: klein, ohne Leerzeichen, `−` als `-`.
pub fn gleich_machen(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).map(|c| if c == '−' || c == '–' { '-' } else { c }).flat_map(|c| c.to_lowercase()).collect()
}

/// Zahl mit Einheit aus einem Anzeigetext lesen. `None`, wenn der Text nicht mit einer Zahl beginnt.
pub fn zahl_lesen(text: &str) -> Option<Zahl> {
    let t = gleich_machen(text);
    let (negativ, rest) = match t.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, t.strip_prefix('+').unwrap_or(&t)),
    };
    let ende = rest.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).unwrap_or(rest.len());
    let (ziffern, einheit) = rest.split_at(ende);
    if !ziffern.contains(|c: char| c.is_ascii_digit()) {
        return None;
    }
    // Stehen Punkt und Komma zusammen, trennt das letzte Zeichen die Nachkommastellen ab und
    // das andere gliedert Tausender („1,234.5“ und „1.234,5“).
    let trenner = ziffern.rfind(['.', ',']);
    let (ganz, bruch) = match trenner {
        Some(i) => (&ziffern[..i], &ziffern[i + 1..]),
        None => (ziffern, ""),
    };
    let dezimal = trenner.map(|i| ziffern.as_bytes()[i] as char);
    let ganz: String = match dezimal {
        // dasselbe Zeichen noch einmal im ganzen Teil: keine Zahl („1.2.3“)
        Some(d) if ganz.contains(d) => return None,
        _ => ganz.chars().filter(|c| c.is_ascii_digit()).collect(),
    };
    if bruch.contains(['.', ',']) {
        return None;
    }
    let roh: f64 = format!("{}.{}", if ganz.is_empty() { "0" } else { &ganz }, if bruch.is_empty() { "0" } else { bruch }).parse().ok()?;
    let (faktor, einheit) = match einheit {
        "" => (1.0, Einheit::Keine),
        "hz" => (1.0, Einheit::Hz),
        "khz" => (1000.0, Einheit::Hz),
        "db" => (1.0, Einheit::Db),
        "ms" => (1.0, Einheit::Ms),
        "s" | "sec" | "sek" => (1000.0, Einheit::Ms),
        "µs" | "μs" | "us" => (0.001, Einheit::Ms),
        "%" => (1.0, Einheit::Prozent),
        e => (1.0, Einheit::Andere(e.to_string())),
    };
    let wert = if negativ { -roh } else { roh } * faktor;
    Some(Zahl { wert, aufloesung: 10f64.powi(-(bruch.len() as i32)) * faktor, einheit })
}

/// Die Zahl am Anfang eines Texts, wie sie dasteht, ohne die Einheit („24 dB/oct“ → „24“).
/// `None`, wenn der Text keine Zahl mit Einheit ist.
pub fn nur_zahl(text: &str) -> Option<String> {
    let t = text.trim();
    let ende = t.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | '+' | '-' | '−'))).unwrap_or(t.len());
    let (zahl, rest) = t.split_at(ende);
    (zahl.contains(|c: char| c.is_ascii_digit()) && !rest.trim().is_empty()).then(|| zahl.replace('−', "-"))
}

/// Zeigt die Anzeige `anzeige` das Ziel `ziel`? Gleicher Text (ohne Rücksicht auf Groß/Klein und
/// Leerzeichen) oder gleiche Zahl im Rahmen der Auflösung der Anzeige.
pub fn passt(ziel: &str, anzeige: &str) -> bool {
    if gleich_machen(ziel) == gleich_machen(anzeige) {
        return true;
    }
    match (zahl_lesen(ziel), zahl_lesen(anzeige)) {
        (Some(z), Some(a)) => z.vertraeglich(&a) && trifft(&a, z.wert),
        _ => false,
    }
}

/// Liegt `ziel` in dem Bereich, der auf die Anzeige `a` rundet?
fn trifft(a: &Zahl, ziel: f64) -> bool {
    (a.wert - ziel).abs() <= 0.5 * a.aufloesung * (1.0 + 1e-6) + 1e-12 * ziel.abs()
}

/// Bis zu so vielen Stufen geht [`wert_suchen`] einzeln durch.
pub const STUFEN_MAX: u32 = 4096;
/// Schritte je Bisektion (Rand auf 2⁻⁴⁰ genau)
const SCHRITTE: usize = 40;
/// Stützstellen für die Probe auf Zahl und Monotonie: 0, 1/8, … 1
const TEILE: usize = 8;

/// Sucht den normierten Wert, bei dem die Anzeige `ziel` zeigt. `anzeige(v)` liefert den Text
/// für den normierten Wert `v`. `stufen` wie in [`super::Parameter::stufen`] (0 = stufenlos,
/// sonst liegt Stufe `i` bei `i / stufen`).
///
/// Liefert den Wert und seine Anzeige. Fehler, wenn keine Stufe passt, das Ziel außerhalb des
/// Bereichs liegt, die Anzeige keine Zahl ist oder nicht monoton läuft.
pub fn wert_suchen(ziel: &str, stufen: u32, anzeige: &mut dyn FnMut(f64) -> Result<String, String>) -> Result<(f64, String), String> {
    let mut texte: Vec<String> = Vec::new();
    if (1..=STUFEN_MAX).contains(&stufen) {
        let wert = |i: usize| i as f64 / stufen as f64;
        for i in 0..=stufen as usize {
            texte.push(anzeige(wert(i))?);
        }
        let z = gleich_machen(ziel);
        if let Some(i) = texte.iter().position(|t| gleich_machen(t) == z) {
            return Ok((wert(i), texte.swap_remove(i)));
        }
        // Zahl gegen Zahl: „12“ trifft „12 dB/oct“, „1“ trifft „1.0“
        if let Some(zz) = zahl_lesen(ziel)
            && let Some(i) = texte.iter().position(|t| zahl_lesen(t).is_some_and(|a| zz.vertraeglich(&a) && (a.wert - zz.wert).abs() <= 1e-9 * zz.wert.abs().max(1.0)))
        {
            return Ok((wert(i), texte.swap_remove(i)));
        }
        let mut liste: Vec<String> = texte.iter().take(24).map(|t| format!("„{t}“")).collect();
        if texte.len() > 24 {
            liste.push("…".into());
        }
        return Err(format!("keine Stufe zeigt „{ziel}“. Stufen: {}", liste.join(", ")));
    }
    // Text an einem Ende des Bereichs: „Brickwall“, „Auto“, „-INF dB“
    let zg = gleich_machen(ziel);
    let mut enden = Vec::new();
    for v in [0.0, 1.0] {
        let text = anzeige(v)?;
        if gleich_machen(&text) == zg {
            return Ok((v, text));
        }
        enden.push(text);
    }
    let z = zahl_lesen(ziel)
        .ok_or_else(|| format!("„{ziel}“ ist keine Zahl, und der Parameter hat keine Stufen zum Durchgehen (an den Enden zeigt er „{}“ und „{}“)", enden[0], enden[1]))?;
    let t = z.wert;
    let mut lies_v = |v: f64| -> Result<(Option<Zahl>, String), String> {
        let text = anzeige(v)?;
        match zahl_lesen(&text) {
            Some(a) if !z.vertraeglich(&a) => Err(format!("Einheit passt nicht: Ziel „{ziel}“, Anzeige „{text}“")),
            a => Ok((a, text)),
        }
    };
    // Stützstellen über den ganzen Bereich. An den Enden darf die Anzeige ein Wort sein; gesucht
    // wird dann nur in dem Stück dazwischen, das Zahlen zeigt.
    let stelle = |k: usize| k as f64 / TEILE as f64;
    let mut stuetzen = Vec::with_capacity(TEILE + 1);
    for k in 0..=TEILE {
        stuetzen.push(lies_v(stelle(k))?);
    }
    let erste = stuetzen.iter().position(|s| s.0.is_some());
    let letzte = stuetzen.iter().rposition(|s| s.0.is_some());
    let (Some(i0), Some(i1)) = (erste, letzte) else {
        return Err(format!("die Anzeige ist keine Zahl (etwa „{}“)", stuetzen[TEILE / 2].1));
    };
    if let Some(k) = (i0..=i1).find(|k| stuetzen[*k].0.is_none()) {
        return Err(format!("Anzeige „{}“ (bei {:.6}) ist keine Zahl", stuetzen[k].1, stelle(k)));
    }
    let mut rand = |aussen: f64, innen: f64| -> Result<f64, String> {
        let (mut a, mut i) = (aussen, innen);
        for _ in 0..SCHRITTE {
            let m = 0.5 * (a + i);
            if lies_v(m)?.0.is_some() {
                i = m;
            } else {
                a = m;
            }
        }
        Ok(i)
    };
    let v0 = if i0 > 0 { rand(stelle(i0 - 1), stelle(i0))? } else { 0.0 };
    let v1 = if i1 < TEILE { rand(stelle(i1 + 1), stelle(i1))? } else { 1.0 };
    let mut lies = |v: f64| -> Result<(Zahl, String), String> {
        let (a, text) = lies_v(v)?;
        a.map(|a| (a, text.clone())).ok_or_else(|| format!("Anzeige „{text}“ (bei {v:.6}) ist keine Zahl"))
    };
    let (unten, text_unten) = lies(v0)?;
    let (oben, text_oben) = lies(v1)?;
    if unten.wert == oben.wert {
        return Err(format!("Anzeige ändert sich nicht mit dem Wert (immer „{text_unten}“)"));
    }
    let steigend = oben.wert > unten.wert;
    // Ab hier läuft `u` von 0 bis 1 über das Stück mit Zahlen, und zwar so, dass die Anzeige mit `u` steigt.
    let nach_v = |u: f64| v0 + if steigend { u } else { 1.0 - u } * (v1 - v0);
    let nicht_monoton = |v: f64, text: &str| format!("Anzeige läuft nicht monoton mit dem Wert (bei {v:.6}: „{text}“); „{ziel}“ lässt sich so nicht suchen");
    let richtung = if steigend { 1.0 } else { -1.0 };
    let mut davor = unten.wert;
    for (k, (a, text)) in stuetzen.iter().enumerate().take(i1 + 1).skip(i0) {
        let w = a.as_ref().expect("oben geprüft").wert;
        if (w - davor) * richtung < 0.0 || (oben.wert - w) * richtung < 0.0 {
            return Err(nicht_monoton(stelle(k), text));
        }
        davor = w;
    }
    let mut lies_u = |u: f64| lies(nach_v(u));
    let (erst, text_erst, letzt, text_letzt) = if steigend { (unten, text_unten, oben, text_oben) } else { (oben, text_oben, unten, text_unten) };
    let hoch = |a: &Zahl| a.wert + 0.5 * a.aufloesung;
    let tief = |a: &Zahl| a.wert - 0.5 * a.aufloesung;
    let luft = |a: &Zahl| 1e-9 * a.aufloesung;
    if tief(&erst) - luft(&erst) > t {
        return Err(format!("„{ziel}“ liegt unter dem Bereich des Parameters („{text_erst}“ … „{text_letzt}“)"));
    }
    if hoch(&letzt) + luft(&letzt) < t {
        return Err(format!("„{ziel}“ liegt über dem Bereich des Parameters („{text_erst}“ … „{text_letzt}“)"));
    }
    // Rand A: kleinstes u, dessen Anzeige das Ziel erreicht
    let erreicht = |a: &Zahl| hoch(a) > t;
    let mut a_u = 0.0;
    let mut bei_a = erst.clone();
    if !erreicht(&erst) {
        let (mut lo, mut hi, mut bei_hi) = (0.0f64, 1.0f64, letzt.clone());
        if !erreicht(&letzt) {
            // Ziel genau am oberen Rand der letzten Anzeige
            lo = 1.0;
        }
        for _ in 0..SCHRITTE {
            if hi - lo <= 0.0 {
                break;
            }
            let m = 0.5 * (lo + hi);
            let (am, _) = lies_u(m)?;
            if erreicht(&am) {
                hi = m;
                bei_hi = am;
            } else {
                lo = m;
            }
        }
        a_u = hi;
        bei_a = bei_hi;
    }
    // Rand B: kleinstes u, dessen Anzeige über dem Ziel liegt
    let vorbei = |a: &Zahl| tief(a) > t;
    if vorbei(&bei_a) {
        let (_, text) = lies_u(a_u)?;
        let (_, text_davor) = lies_u((a_u - 1e-9).max(0.0))?;
        return Err(format!("die Anzeige kann „{ziel}“ nicht zeigen: Sie springt von „{text_davor}“ auf „{text}“"));
    }
    let mut b_u = 1.0;
    let mut bei_b = None;
    if vorbei(&letzt) {
        let (mut lo, mut hi, mut bei_hi) = (a_u, 1.0f64, letzt.clone());
        for _ in 0..SCHRITTE {
            let m = 0.5 * (lo + hi);
            let (am, _) = lies_u(m)?;
            if vorbei(&am) {
                hi = m;
                bei_hi = am;
            } else {
                lo = m;
            }
        }
        b_u = hi;
        bei_b = Some(bei_hi);
    }
    // An jedem Rand wechselt die Anzeige, dort ist der wahre Wert also bekannt: die untere
    // Rundungsgrenze der Anzeige, die am Rand beginnt. Dazwischen wird linear geteilt. Das gilt
    // auch, wenn die Anzeige zwischen den Rändern ihre Stellenzahl wechselt („999.9 Hz“,
    // „1.00 kHz“). An den Enden des Bereichs gilt die Anzeige selbst (Bereiche enden auf runden
    // Zahlen).
    let w_a = if a_u == 0.0 { erst.wert } else { tief(&bei_a) };
    let w_b = match &bei_b {
        Some(b) => tief(b),
        None => letzt.wert,
    };
    let anteil = if w_b > w_a { ((t - w_a) / (w_b - w_a)).clamp(0.0, 1.0) } else { 0.5 };
    let u = a_u + anteil * (b_u - a_u);
    let (am, text) = lies_u(u)?;
    if !trifft(&am, t) {
        return Err(nicht_monoton(nach_v(u), &text));
    }
    Ok((nach_v(u), text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zahlen_und_einheiten() {
        let z = |t: &str| zahl_lesen(t).unwrap();
        assert_eq!(z("1000 Hz"), Zahl { wert: 1000.0, aufloesung: 1.0, einheit: Einheit::Hz });
        assert_eq!(z("1,80 kHz").wert, 1800.0);
        assert!((z("1,80 kHz").aufloesung - 10.0).abs() < 1e-9);
        assert_eq!(z("+6 dB").wert, 6.0);
        assert_eq!(z("−12,5 dB"), Zahl { wert: -12.5, aufloesung: 0.1, einheit: Einheit::Db });
        assert_eq!(z("-6.5").einheit, Einheit::Keine);
        assert_eq!(z("0.25 s").wert, 250.0);
        assert_eq!(z("250ms").wert, 250.0);
        assert_eq!(z("50 %"), Zahl { wert: 50.0, aufloesung: 1.0, einheit: Einheit::Prozent });
        assert_eq!(z("4.0:1").einheit, Einheit::Andere(":1".into()));
        assert_eq!(z("12 dB/oct").einheit, Einheit::Andere("db/oct".into()));
        assert_eq!(z("1,234.5 Hz").wert, 1234.5);
        assert_eq!(z("1.234,5 Hz").wert, 1234.5);
        assert_eq!(z(".5").wert, 0.5);
        assert!(zahl_lesen("Bell").is_none());
        assert!(zahl_lesen("-inf dB").is_none());
        assert!(zahl_lesen("1.2.3").is_none());
        assert!(zahl_lesen("").is_none());
    }

    #[test]
    fn passt_nach_text_und_zahl() {
        assert!(passt("bell", " Bell "));
        assert!(passt("1 kHz", "1000 Hz"));
        assert!(passt("1000", "1.00 kHz"));
        assert!(passt("1004 Hz", "1.00 kHz"), "rundet auf diese Anzeige");
        assert!(!passt("1006 Hz", "1.00 kHz"));
        assert!(!passt("6 dB", "6 Hz"));
        assert!(!passt("Bell", "Shelf"));
    }

    /// Anzeige wie ein Frequenzregler: logarithmisch 10 Hz … 30 kHz, ab 1 kHz in kHz mit zwei Stellen.
    fn frequenz(v: f64) -> Result<String, String> {
        let f = 10.0 * 3000f64.powf(v);
        Ok(if f >= 1000.0 { format!("{:.2} kHz", f / 1000.0) } else { format!("{f:.1} Hz") })
    }
    fn frequenz_wahr(v: f64) -> f64 {
        10.0 * 3000f64.powf(v)
    }

    #[test]
    fn stufenlos_trifft_die_mitte_der_anzeige() {
        for ziel in ["1000 Hz", "1 kHz", "100", "20 Hz", "12,5 kHz", "30 kHz", "10 Hz", "997 Hz"] {
            let (v, text) = wert_suchen(ziel, 0, &mut frequenz).unwrap();
            let soll = zahl_lesen(ziel).unwrap().wert;
            let ist = frequenz_wahr(v);
            assert!(passt(ziel, &text), "{ziel}: Anzeige {text}");
            assert!((ist / soll - 1.0).abs() < 2e-5, "{ziel}: {ist} Hz");
        }
        // Ziel feiner als die Anzeige: anteilig zwischen den Rändern
        let (v, text) = wert_suchen("1234 Hz", 0, &mut frequenz).unwrap();
        assert_eq!(text, "1.23 kHz");
        assert!((frequenz_wahr(v) - 1234.0).abs() < 0.05, "{}", frequenz_wahr(v));
    }

    #[test]
    fn fallende_anzeige_und_grenzen() {
        let mut fallend = |v: f64| Ok(format!("{:+.2} dB", 30.0 - 60.0 * v));
        let (v, _) = wert_suchen("6 dB", 0, &mut fallend).unwrap();
        assert!((v - 0.4).abs() < 1e-6, "{v}");
        let (v, _) = wert_suchen("-30", 0, &mut fallend).unwrap();
        assert_eq!(v, 1.0);
        let (v, _) = wert_suchen("+30 dB", 0, &mut fallend).unwrap();
        assert_eq!(v, 0.0);
        assert!(wert_suchen("31 dB", 0, &mut fallend).unwrap_err().contains("über dem Bereich"));
        assert!(wert_suchen("-40 dB", 0, &mut fallend).unwrap_err().contains("unter dem Bereich"));
        assert!(wert_suchen("6 Hz", 0, &mut fallend).unwrap_err().contains("Einheit"));
        assert!(wert_suchen("laut", 0, &mut fallend).unwrap_err().contains("keine Zahl"));
    }

    #[test]
    fn nicht_monoton_und_spruenge_sind_fehler() {
        let mut huegel = |v: f64| Ok(format!("{:.2}", (v * std::f64::consts::PI).sin() + v));
        assert!(wert_suchen("0.5", 0, &mut huegel).unwrap_err().contains("monoton"));
        // Anzeige in ganzen Schritten von 0,5, zeigt aber zwei Stellen
        let mut grob = |v: f64| Ok(format!("{:.2}", (v * 20.0).round() / 2.0));
        assert!(wert_suchen("1.2", 0, &mut grob).unwrap_err().contains("springt"));
        assert!(wert_suchen("1.5", 0, &mut grob).is_ok());
        let mut fest = |_: f64| Ok("3 dB".to_string());
        assert!(wert_suchen("4 dB", 0, &mut fest).unwrap_err().contains("ändert sich nicht"));
        // steht das Ziel wörtlich an einem Ende, gilt das Ende
        assert_eq!(wert_suchen("3 dB", 0, &mut fest).unwrap().0, 0.0);
    }

    #[test]
    fn wort_am_ende_des_bereichs() {
        // Flanke wie bei einem EQ: 0 … 96 dB/oct, die obersten 5 % zeigen „Brickwall“
        let mut flanke = |v: f64| Ok(if v > 0.95 { "Brickwall".to_string() } else { format!("{:.1} dB/oct", v / 0.95 * 96.0) });
        assert_eq!(wert_suchen("brickwall", 0, &mut flanke).unwrap(), (1.0, "Brickwall".to_string()));
        let (v, text) = wert_suchen("24 dB/oct", 0, &mut flanke).unwrap();
        assert_eq!(text, "24.0 dB/oct");
        assert!((v - 0.2375).abs() < 1e-6, "{v}");
        let (v, _) = wert_suchen("96", 0, &mut flanke).unwrap();
        assert!((v - 0.95).abs() < 1e-6, "{v}");
        assert!(wert_suchen("120", 0, &mut flanke).unwrap_err().contains("über dem Bereich"));
        // Pegel mit „-INF dB“ ganz unten, fallend von +36 dB
        let mut pegel = |v: f64| Ok(if v >= 1.0 { "-INF dB".to_string() } else { format!("{:+.2} dB", 36.0 - 96.0 * v) });
        assert_eq!(wert_suchen("-inf db", 0, &mut pegel).unwrap().0, 1.0);
        let (v, _) = wert_suchen("-3 dB", 0, &mut pegel).unwrap();
        assert!((v - 39.0 / 96.0).abs() < 1e-6, "{v}");
        let e = wert_suchen("Auto", 0, &mut pegel).unwrap_err();
        assert!(e.contains("„+36.00 dB“") && e.contains("„-INF dB“"), "{e}");
        // Wort mitten im Bereich: keine Suche möglich
        let mut loch = |v: f64| Ok(if (0.4..0.6).contains(&v) { "aus".to_string() } else { format!("{v:.3}") });
        assert!(wert_suchen("0.2", 0, &mut loch).unwrap_err().contains("keine Zahl"));
    }

    #[test]
    fn zahl_ohne_einheit() {
        assert_eq!(nur_zahl("24 dB/oct").as_deref(), Some("24"));
        assert_eq!(nur_zahl(" −6,5dB").as_deref(), Some("-6,5"));
        assert_eq!(nur_zahl("24"), None);
        assert_eq!(nur_zahl("Bell"), None);
    }

    #[test]
    fn stufen_nach_text_und_zahl() {
        let namen = ["Bell", "Low Shelf", "High Shelf", "12 dB/oct"];
        let mut wahl = |v: f64| Ok(namen[(v * 3.0).round() as usize].to_string());
        assert_eq!(wert_suchen("low shelf", 3, &mut wahl).unwrap(), (1.0 / 3.0, "Low Shelf".to_string()));
        assert_eq!(wert_suchen("HighShelf", 3, &mut wahl).unwrap().0, 2.0 / 3.0);
        assert_eq!(wert_suchen("12", 3, &mut wahl).unwrap().0, 1.0);
        let e = wert_suchen("Notch", 3, &mut wahl).unwrap_err();
        assert!(e.contains("„Bell“") && e.contains("Notch"), "{e}");
    }
}
