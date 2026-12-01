//! Kurvenbilder als SVG, von Hand geschrieben. Ein [`Bild`] hat ein oder zwei Felder
//! übereinander (unten z. B. die Differenz), jedes mit eigener y-Achse und gemeinsamer x-Achse.
//!
//! Feste Größe, heller Hintergrund, alle Koordinaten mit zwei Nachkommastellen: dieselben Daten
//! ergeben dieselbe Datei.
use super::zahl::dez;
use std::fmt::Write as _;

// Farben: Reihen in fester Reihenfolge, Text und Gitter in Grautönen.
pub(crate) const BLAU: &str = "#257de0";
pub(crate) const ORANGE: &str = "#f47230";
pub(crate) const VIOLETT: &str = "#6a4ce2";
pub(crate) const FARBEN: [&str; 8] = [BLAU, ORANGE, "#00b894", "#f2a600", "#ee7fac", "#008a17", VIOLETT, "#ec4647"];
pub(crate) const TINTE: &str = "#191919";
pub(crate) const TINTE_2: &str = "#666666";
pub(crate) const GRAU: &str = "#9a9a9a";
const GITTER: &str = "#e7e7e7";
const GITTER_FEIN: &str = "#f3f3f3";
const ACHSE: &str = "#c2c2c2";
const GRUND: &str = "#ffffff";
const SCHRIFT: &str = "system-ui, -apple-system, 'Segoe UI', Helvetica, Arial, sans-serif";

/// Strichmuster der zweiten Reihe, damit sie auch ohne Farbe zu unterscheiden ist.
pub(crate) const STRICH: &str = "7 4";

pub(crate) const BREITE: f64 = 960.0;
const HOEHE_1: f64 = 420.0;
const HOEHE_2: f64 = 640.0;
const LINKS: f64 = 76.0;
const RECHTS: f64 = 24.0;
const UNTEN: f64 = 56.0;
const LUECKE: f64 = 36.0;

/// Achse mit Bereich, Strichen und Titel.
#[derive(Clone, Debug)]
pub(crate) struct Achse {
    pub von: f64,
    pub bis: f64,
    pub log: bool,
    pub striche: Vec<(f64, String)>,
    pub neben: Vec<f64>,
    pub titel: String,
}

fn schoener_schritt(roh: f64) -> f64 {
    if !roh.is_finite() || roh <= 0.0 {
        return 1.0;
    }
    let e = roh.log10().floor() as i32;
    let p = 10f64.powi(e);
    let m = roh / p;
    let f = if m <= 1.000_000_1 {
        1.0
    } else if m <= 2.000_000_1 {
        2.0
    } else if m <= 5.000_000_1 {
        5.0
    } else {
        10.0
    };
    f * p
}

/// Schritte für Winkel: Vielfache, die man kennt.
fn winkel_schritt(roh: f64) -> f64 {
    if roh <= 10.0 {
        return schoener_schritt(roh);
    }
    let mut s = 15.0;
    for kandidat in [15.0, 30.0, 45.0, 90.0, 180.0, 360.0] {
        s = kandidat;
        if kandidat >= roh {
            return s;
        }
    }
    while s < roh {
        s *= 2.0;
    }
    s
}

fn stellen(schritt: f64) -> usize {
    let e = (schritt.log10() + 1e-9).floor();
    if e < 0.0 { (-e) as usize } else { 0 }
}

fn striche(von: f64, bis: f64, schritt: f64) -> Vec<(f64, String)> {
    // Unsinnige Bereiche (Schritt null, Tausende von Strichen) bekommen keine Striche.
    let anzahl = (bis - von) / schritt;
    if !anzahl.is_finite() || !(0.0..=200.0).contains(&anzahl) {
        return Vec::new();
    }
    let n = stellen(schritt);
    let k0 = (von / schritt - 1e-6).ceil() as i64;
    let k1 = (bis / schritt + 1e-6).floor() as i64;
    let name = |v: f64| if schritt >= 1e6 { format!("{v:e}").replace('.', ",").replace('-', "−") } else { dez(v, n) };
    (k0..=k1).map(|k| (k as f64 * schritt, name(k as f64 * schritt))).collect()
}

/// Bereich der Daten, wie ihn eine Achse verträgt: endlich, geordnet, ohne Überlauf der Spanne.
fn datenbereich(dmin: f64, dmax: f64) -> (f64, f64) {
    const GRENZE: f64 = 1e150;
    if dmin.is_finite() && dmax.is_finite() && dmin <= dmax { (dmin.clamp(-GRENZE, GRENZE), dmax.clamp(-GRENZE, GRENZE)) } else { (0.0, 0.0) }
}

impl Achse {
    /// Lineare Achse, die den Bereich der Daten mit etwas Rand auf runde Striche erweitert.
    /// `min_spanne` verhindert, dass Rundungsrauschen zur Kurve aufgeblasen wird.
    pub fn linear(dmin: f64, dmax: f64, min_spanne: f64, ziel: usize, titel: &str) -> Achse {
        Achse::linear_mit(dmin, dmax, min_spanne, ziel, titel, schoener_schritt)
    }

    /// Wie [`Achse::linear`], mit Schritten von 45°, 90°, 180° … für Winkel.
    pub fn winkel(dmin: f64, dmax: f64, min_spanne: f64, ziel: usize, titel: &str) -> Achse {
        Achse::linear_mit(dmin, dmax, min_spanne, ziel, titel, winkel_schritt)
    }

    fn linear_mit(dmin: f64, dmax: f64, min_spanne: f64, ziel: usize, titel: &str, schritt: fn(f64) -> f64) -> Achse {
        let (mut lo, mut hi) = datenbereich(dmin, dmax);
        if hi - lo < min_spanne {
            // Mitte auf ein rundes Raster ziehen, damit Rundungsrauschen die Achse nicht schief macht.
            let halb = 0.5 * min_spanne;
            let mut mitte = 0.5 * (lo + hi);
            let rund = (mitte / halb).round() * halb;
            if lo >= rund - halb && hi <= rund + halb {
                mitte = rund;
            }
            lo = mitte - halb;
            hi = mitte + halb;
        } else {
            let rand = 0.06 * (hi - lo);
            lo -= rand;
            hi += rand;
        }
        let s = schritt((hi - lo) / ziel.max(1) as f64);
        let von = (lo / s + 1e-6).floor() * s;
        let bis = (hi / s - 1e-6).ceil() * s;
        Achse { von, bis, log: false, striche: striche(von, bis, s), neben: Vec::new(), titel: titel.into() }
    }

    /// Lineare Achse mit genau diesem Bereich; Striche auf runden Werten darin.
    pub fn fest(von: f64, bis: f64, ziel: usize, titel: &str) -> Achse {
        let (von, bis) = if bis > von { datenbereich(von, bis) } else { (0.0, 1.0) };
        let (von, bis) = if bis > von { (von, bis) } else { (0.0, 1.0) };
        let s = schoener_schritt((bis - von) / ziel.max(1) as f64);
        Achse { von, bis, log: false, striche: striche(von, bis, s), neben: Vec::new(), titel: titel.into() }
    }

    /// Lineare Achse über den Bereich der Daten mit 3 % Rand, Striche auf runden Werten darin.
    pub fn rand(dmin: f64, dmax: f64, min_spanne: f64, ziel: usize, titel: &str) -> Achse {
        let (mut lo, mut hi) = datenbereich(dmin, dmax);
        if hi - lo < min_spanne {
            let mitte = 0.5 * (lo + hi);
            lo = mitte - 0.5 * min_spanne;
            hi = mitte + 0.5 * min_spanne;
        }
        let r = 0.03 * (hi - lo);
        Achse::fest(lo - r, hi + r, ziel, titel)
    }

    /// Lineare Achse mit genau diesem Bereich und dieser Schrittweite.
    pub fn schritte(von: f64, bis: f64, schritt: f64, titel: &str) -> Achse {
        Achse { von, bis, log: false, striche: striche(von, bis, schritt), neben: Vec::new(), titel: titel.into() }
    }

    /// Wie [`Achse::fest`] für Dinge, die man zählt (Samples): Striche nur auf ganzen Zahlen.
    pub fn ganz(von: f64, bis: f64, ziel: usize, titel: &str) -> Achse {
        let (von, bis) = if bis > von { datenbereich(von, bis) } else { (0.0, 1.0) };
        let (von, bis) = if bis > von { (von, bis) } else { (0.0, 1.0) };
        let s = schoener_schritt((bis - von) / ziel.max(1) as f64).max(1.0);
        Achse { von, bis, log: false, striche: striche(von, bis, s), neben: Vec::new(), titel: titel.into() }
    }

    /// Logarithmische Frequenzachse mit Strichen bei 1, 2, 5 je Dekade.
    pub fn frequenz(von: f64, bis: f64) -> Achse {
        let (von, bis) = if von > 0.0 && bis > von { (von, bis) } else { (20.0, 20_000.0) };
        let mut haupt = Vec::new();
        let mut neben = Vec::new();
        for dekade in 0..7 {
            let p = 10f64.powi(dekade);
            for m in 1..=9 {
                let f = m as f64 * p;
                if f < von * 0.999_999 || f > bis * 1.000_001 {
                    continue;
                }
                if matches!(m, 1 | 2 | 5) {
                    let text = if f < 1000.0 { dez(f, 0) } else { format!("{}k", dez(f / 1000.0, 0)) };
                    haupt.push((f, text));
                } else {
                    neben.push(f);
                }
            }
        }
        Achse { von, bis, log: true, striche: haupt, neben, titel: "Frequenz in Hz".into() }
    }

    /// Lage eines Werts auf der Achse, 0 = Anfang, 1 = Ende. `None` für Werte, die es auf der
    /// Achse nicht gibt (nicht endlich, auf einer Log-Achse ≤ 0).
    pub fn lage(&self, v: f64) -> Option<f64> {
        if !v.is_finite() {
            return None;
        }
        let l = if self.log {
            if v <= 0.0 {
                return None;
            }
            (v / self.von).ln() / (self.bis / self.von).ln()
        } else {
            (v - self.von) / (self.bis - self.von)
        };
        if l.is_finite() { Some(l.clamp(-50.0, 51.0)) } else { None }
    }

    pub fn enthaelt(&self, v: f64) -> bool {
        matches!(self.lage(v), Some(l) if (-1e-9..=1.0 + 1e-9).contains(&l))
    }
}

/// Kopf eines Stiels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kopf {
    Kein,
    Voll,
    Hohl,
}

/// Was in einem Feld gezeichnet wird. Koordinaten in Einheiten der Achsen.
#[derive(Clone, Debug)]
pub(crate) enum Marke {
    /// Linienzug; nicht endliche Werte unterbrechen ihn.
    Linie {
        x: Vec<f64>,
        y: Vec<f64>,
        farbe: &'static str,
        breite: f64,
        strich: Option<&'static str>,
        punkte: bool,
    },
    /// Senkrechte Striche von `basis` (oder vom unteren Rand) bis zum Wert.
    Stiele {
        x: Vec<f64>,
        y: Vec<f64>,
        farbe: &'static str,
        breite: f64,
        versatz: f64,
        kopf: Kopf,
        basis: Option<f64>,
    },
    Punkte {
        x: Vec<f64>,
        y: Vec<f64>,
        farbe: &'static str,
        hohl: bool,
        radius: f64,
    },
    Senkrechte {
        x: f64,
        farbe: &'static str,
    },
    Waagerechte {
        y: f64,
        farbe: &'static str,
        strich: Option<&'static str>,
    },
    /// Beschriftung neben einem Punkt. Wird weggelassen, wenn sie keinen freien Platz findet.
    Text {
        x: f64,
        y: f64,
        text: String,
    },
}

/// Zeichen eines Legendeneintrags.
#[derive(Clone, Debug)]
pub(crate) enum Zeichen {
    Linie {
        breite: f64,
        strich: Option<&'static str>,
    },
    Punkt {
        hohl: bool,
    },
    Stiel {
        kopf: Kopf,
    },
    /// nur Text (Hinweis in der Legende)
    Kein,
}

#[derive(Clone, Debug)]
pub(crate) struct Eintrag {
    pub name: String,
    pub farbe: &'static str,
    pub zeichen: Zeichen,
}

impl Eintrag {
    pub fn linie(name: &str, farbe: &'static str, strich: Option<&'static str>) -> Eintrag {
        Eintrag { name: name.into(), farbe, zeichen: Zeichen::Linie { breite: 2.0, strich } }
    }
    pub fn hinweis(text: &str) -> Eintrag {
        Eintrag { name: text.into(), farbe: TINTE_2, zeichen: Zeichen::Kein }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Feld {
    pub xa: Achse,
    pub ya: Achse,
    pub marken: Vec<Marke>,
}

/// Ein Bild mit Titel, Legende und ein oder zwei Feldern. Bei zwei Feldern gilt die x-Achse des
/// unteren für beide.
#[derive(Clone, Debug)]
pub(crate) struct Bild {
    pub titel: String,
    pub legende: Vec<Eintrag>,
    pub felder: Vec<Feld>,
}

/// Koordinate mit zwei Nachkommastellen, nie „-0.00“.
fn k(v: f64) -> String {
    let s = format!("{v:.2}");
    if s == "-0.00" { "0.00".into() } else { s }
}

/// Text für XML maskieren.
pub(crate) fn xml(s: &str) -> String {
    let mut aus = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => aus.push_str("&amp;"),
            '<' => aus.push_str("&lt;"),
            '>' => aus.push_str("&gt;"),
            '"' => aus.push_str("&quot;"),
            c if (c as u32) < 0x20 => aus.push(' '),
            c => aus.push(c),
        }
    }
    aus
}

/// Geschätzte Breite eines Texts in Pixeln (für Legende und Beschriftungen).
fn textbreite(s: &str, groesse: f64) -> f64 {
    s.chars().count() as f64 * groesse * 0.56
}

fn kuerzen(s: &str, max: usize) -> String {
    if s.chars().count() <= max { s.to_string() } else { format!("{}…", s.chars().take(max - 1).collect::<String>()) }
}

struct Rahmen {
    x: f64,
    y: f64,
    b: f64,
    h: f64,
}

impl Rahmen {
    fn px(&self, a: &Achse, v: f64) -> Option<f64> {
        a.lage(v).map(|l| self.x + l * self.b)
    }
    fn py(&self, a: &Achse, v: f64) -> Option<f64> {
        a.lage(v).map(|l| self.y + self.h - l * self.h)
    }
}

/// Linienzug in Pixel umrechnen: Stücke zwischen Lücken, Punkte weit außerhalb der x-Achse weg,
/// sehr dichte Züge je halbem Pixel auf Anfang, Tiefpunkt, Hochpunkt und Ende ausgedünnt.
fn zuege(r: &Rahmen, feld: &Feld, x: &[f64], y: &[f64]) -> Vec<Vec<(f64, f64)>> {
    let n = x.len().min(y.len());
    let lagen: Vec<Option<(f64, f64)>> = (0..n).map(|i| feld.xa.lage(x[i]).zip(feld.ya.lage(y[i]))).collect();
    let drin = |i: usize| matches!(lagen[i], Some((lx, _)) if (0.0..=1.0).contains(&lx));
    let mut aus = Vec::new();
    let mut zug: Vec<(f64, f64)> = Vec::new();
    for (i, lage) in lagen.iter().enumerate() {
        let behalten = lage.is_some() && (drin(i) || (i > 0 && drin(i - 1)) || (i + 1 < n && drin(i + 1)));
        match (behalten, *lage) {
            (true, Some((lx, ly))) => zug.push((r.x + lx * r.b, r.y + r.h - ly * r.h)),
            _ => {
                if !zug.is_empty() {
                    aus.push(std::mem::take(&mut zug));
                }
            }
        }
    }
    if !zug.is_empty() {
        aus.push(zug);
    }
    aus.into_iter().map(ausduennen).collect()
}

fn ausduennen(zug: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    if zug.len() <= 3000 {
        return zug;
    }
    let mut aus = Vec::new();
    let mut i = 0;
    while i < zug.len() {
        let spalte = (zug[i].0 * 2.0).floor();
        let mut j = i;
        let (mut tief, mut hoch) = (i, i);
        while j < zug.len() && (zug[j].0 * 2.0).floor() == spalte {
            if zug[j].1 < zug[tief].1 {
                tief = j;
            }
            if zug[j].1 > zug[hoch].1 {
                hoch = j;
            }
            j += 1;
        }
        let mut wahl = [i, tief.min(hoch), tief.max(hoch), j - 1];
        wahl.sort_unstable();
        let mut letzter = usize::MAX;
        for w in wahl {
            if w != letzter {
                aus.push(zug[w]);
                letzter = w;
            }
        }
        i = j;
    }
    aus
}

fn strich_attr(strich: Option<&str>) -> String {
    match strich {
        Some(s) => format!(" stroke-dasharray=\"{s}\""),
        None => String::new(),
    }
}

fn kreis(s: &mut String, x: f64, y: f64, radius: f64, farbe: &str, hohl: bool) {
    if hohl {
        let _ = writeln!(s, "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{GRUND}\" stroke=\"{farbe}\" stroke-width=\"1.50\"/>", k(x), k(y), k(radius));
    } else {
        let _ = writeln!(s, "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{farbe}\" stroke=\"{GRUND}\" stroke-width=\"1.00\"/>", k(x), k(y), k(radius));
    }
}

#[allow(clippy::too_many_arguments)]
fn text(s: &mut String, x: f64, y: f64, anker: &str, groesse: u32, farbe: &str, zusatz: &str, inhalt: &str) {
    let _ = writeln!(s, "<text x=\"{}\" y=\"{}\" text-anchor=\"{anker}\" font-size=\"{groesse}\" fill=\"{farbe}\"{zusatz}>{}</text>", k(x), k(y), xml(inhalt));
}

impl Bild {
    /// Das Bild als SVG-Text.
    pub fn svg(&self) -> String {
        let zwei = self.felder.len() >= 2;
        let hoehe = if zwei { HOEHE_2 } else { HOEHE_1 };
        let mut s = String::new();
        let _ = writeln!(
            s,
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{b}\" height=\"{h}\" viewBox=\"0 0 {b} {h}\" font-family=\"{SCHRIFT}\" role=\"img\">",
            b = BREITE as u32,
            h = hoehe as u32
        );
        let _ = writeln!(s, "<title>{}</title>", xml(&self.titel));
        let _ = writeln!(s, "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"{GRUND}\"/>", BREITE as u32, hoehe as u32);
        text(&mut s, LINKS, 26.0, "start", 15, TINTE, " font-weight=\"600\"", &kuerzen(&self.titel, 110));

        // Legende: Einträge nebeneinander, bei Bedarf in weiteren Zeilen.
        let mut zeilen = 0usize;
        if !self.legende.is_empty() {
            zeilen = 1;
            let mut x = LINKS;
            for e in &self.legende {
                let name = kuerzen(&e.name, 60);
                let zeichen_b = if matches!(e.zeichen, Zeichen::Kein) { 0.0 } else { 34.0 };
                let b = zeichen_b + textbreite(&name, 12.0) + 22.0;
                if x > LINKS && x + b > BREITE - RECHTS + 22.0 {
                    zeilen += 1;
                    x = LINKS;
                }
                let y = 46.0 + (zeilen - 1) as f64 * 18.0;
                let ym = y - 4.0;
                match &e.zeichen {
                    Zeichen::Linie { breite, strich } => {
                        let _ = writeln!(
                            s,
                            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{}/>",
                            k(x),
                            k(ym),
                            k(x + 26.0),
                            k(ym),
                            e.farbe,
                            k(*breite),
                            strich_attr(*strich)
                        );
                    }
                    Zeichen::Punkt { hohl } => kreis(&mut s, x + 13.0, ym, 4.0, e.farbe, *hohl),
                    Zeichen::Stiel { kopf } => {
                        let _ = writeln!(
                            s,
                            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"2.00\"/>",
                            k(x + 13.0),
                            k(ym + 7.0),
                            k(x + 13.0),
                            k(ym - 5.0),
                            e.farbe
                        );
                        if *kopf != Kopf::Kein {
                            kreis(&mut s, x + 13.0, ym - 5.0, 3.0, e.farbe, *kopf == Kopf::Hohl);
                        }
                    }
                    Zeichen::Kein => {}
                }
                text(&mut s, x + zeichen_b, y, "start", 12, if matches!(e.zeichen, Zeichen::Kein) { TINTE_2 } else { TINTE }, "", &name);
                x += b;
            }
        }

        let oben = if zeilen == 0 { 46.0 } else { 62.0 + (zeilen - 1) as f64 * 18.0 };
        let frei = hoehe - oben - UNTEN;
        let rahmen: Vec<Rahmen> = if zwei {
            let h1 = ((frei - LUECKE) * 0.58).floor();
            let h2 = frei - LUECKE - h1;
            vec![Rahmen { x: LINKS, y: oben, b: BREITE - LINKS - RECHTS, h: h1 }, Rahmen { x: LINKS, y: oben + h1 + LUECKE, b: BREITE - LINKS - RECHTS, h: h2 }]
        } else {
            vec![Rahmen { x: LINKS, y: oben, b: BREITE - LINKS - RECHTS, h: frei }]
        };

        for (nr, (feld, r)) in self.felder.iter().zip(&rahmen).enumerate() {
            let unterstes = nr + 1 == rahmen.len();
            feld_zeichnen(&mut s, feld, r, nr, unterstes);
        }
        s.push_str("</svg>\n");
        s
    }
}

fn feld_zeichnen(s: &mut String, feld: &Feld, r: &Rahmen, nr: usize, x_beschriften: bool) {
    let (xa, ya) = (&feld.xa, &feld.ya);
    let unten = r.y + r.h;
    let rechts = r.x + r.b;

    // Gitter
    for f in &xa.neben {
        if let Some(x) = r.px(xa, *f) {
            let _ = writeln!(s, "<line x1=\"{0}\" y1=\"{1}\" x2=\"{0}\" y2=\"{2}\" stroke=\"{GITTER_FEIN}\" stroke-width=\"1\"/>", k(x), k(r.y), k(unten));
        }
    }
    for (v, _) in &xa.striche {
        if let Some(x) = r.px(xa, *v) {
            let _ = writeln!(s, "<line x1=\"{0}\" y1=\"{1}\" x2=\"{0}\" y2=\"{2}\" stroke=\"{GITTER}\" stroke-width=\"1\"/>", k(x), k(r.y), k(unten));
        }
    }
    for (v, _) in &ya.striche {
        if let Some(y) = r.py(ya, *v) {
            let farbe = if *v == 0.0 && !ya.log { ACHSE } else { GITTER };
            let _ = writeln!(s, "<line x1=\"{1}\" y1=\"{0}\" x2=\"{2}\" y2=\"{0}\" stroke=\"{farbe}\" stroke-width=\"1\"/>", k(y), k(r.x), k(rechts));
        }
    }
    // Achsen links und unten
    let _ = writeln!(s, "<line x1=\"{0}\" y1=\"{1}\" x2=\"{0}\" y2=\"{2}\" stroke=\"{ACHSE}\" stroke-width=\"1\"/>", k(r.x), k(r.y), k(unten));
    let _ = writeln!(s, "<line x1=\"{1}\" y1=\"{0}\" x2=\"{2}\" y2=\"{0}\" stroke=\"{ACHSE}\" stroke-width=\"1\"/>", k(unten), k(r.x), k(rechts));

    // Daten, auf das Feld beschnitten
    let _ = writeln!(s, "<clipPath id=\"feld{nr}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/></clipPath>", k(r.x), k(r.y), k(r.b), k(r.h));
    let _ = writeln!(s, "<g clip-path=\"url(#feld{nr})\">");
    for marke in &feld.marken {
        match marke {
            Marke::Linie { x, y, farbe, breite, strich, punkte } => {
                let stuecke = zuege(r, feld, x, y);
                let anzahl: usize = stuecke.iter().map(Vec::len).sum();
                for zug in &stuecke {
                    if zug.len() == 1 {
                        kreis(s, zug[0].0, zug[0].1, 3.0, farbe, false);
                        continue;
                    }
                    let _ = write!(
                        s,
                        "<polyline fill=\"none\" stroke=\"{farbe}\" stroke-width=\"{}\" stroke-linejoin=\"round\" stroke-linecap=\"round\"{} points=\"",
                        k(*breite),
                        strich_attr(*strich)
                    );
                    for (i, (px, py)) in zug.iter().enumerate() {
                        if i > 0 {
                            s.push(' ');
                        }
                        let _ = write!(s, "{},{}", k(*px), k(*py));
                    }
                    s.push_str("\"/>\n");
                }
                if *punkte && anzahl <= 80 {
                    for (px, py) in stuecke.iter().flatten() {
                        kreis(s, *px, *py, 3.0, farbe, false);
                    }
                }
            }
            Marke::Stiele { x, y, farbe, breite, versatz, kopf, basis } => {
                let fuss = basis.and_then(|b| r.py(ya, b)).unwrap_or(unten).clamp(r.y, unten);
                for (vx, vy) in x.iter().zip(y) {
                    if !xa.enthaelt(*vx) {
                        continue;
                    }
                    let (Some(px), Some(py)) = (r.px(xa, *vx), r.py(ya, *vy)) else {
                        continue;
                    };
                    if basis.is_none() && py >= unten {
                        continue;
                    }
                    let px = px + versatz;
                    let _ = writeln!(
                        s,
                        "<line x1=\"{0}\" y1=\"{1}\" x2=\"{0}\" y2=\"{2}\" stroke=\"{farbe}\" stroke-width=\"{3}\"/>",
                        k(px),
                        k(fuss),
                        k(py),
                        k(*breite)
                    );
                    if *kopf != Kopf::Kein {
                        kreis(s, px, py, 3.0, farbe, *kopf == Kopf::Hohl);
                    }
                }
            }
            Marke::Punkte { x, y, farbe, hohl, radius } => {
                for (vx, vy) in x.iter().zip(y) {
                    if !xa.enthaelt(*vx) {
                        continue;
                    }
                    if let (Some(px), Some(py)) = (r.px(xa, *vx), r.py(ya, *vy)) {
                        kreis(s, px, py, *radius, farbe, *hohl);
                    }
                }
            }
            Marke::Senkrechte { x, farbe } => {
                if let Some(px) = r.px(xa, *x) {
                    let _ = writeln!(s, "<line x1=\"{0}\" y1=\"{1}\" x2=\"{0}\" y2=\"{2}\" stroke=\"{farbe}\" stroke-width=\"1\"/>", k(px), k(r.y), k(unten));
                }
            }
            Marke::Waagerechte { y, farbe, strich } => {
                if let Some(py) = r.py(ya, *y) {
                    let _ = writeln!(
                        s,
                        "<line x1=\"{1}\" y1=\"{0}\" x2=\"{2}\" y2=\"{0}\" stroke=\"{farbe}\" stroke-width=\"1\"{3}/>",
                        k(py),
                        k(r.x),
                        k(rechts),
                        strich_attr(*strich)
                    );
                }
            }
            Marke::Text { .. } => {}
        }
    }
    s.push_str("</g>\n");

    // Beschriftung der Achsen
    for (v, name) in &ya.striche {
        if let Some(y) = r.py(ya, *v) {
            text(s, r.x - 8.0, y + 4.0, "end", 11, TINTE_2, "", name);
        }
    }
    let mitte = r.y + 0.5 * r.h;
    let _ = writeln!(
        s,
        "<text x=\"18.00\" y=\"{0}\" text-anchor=\"middle\" font-size=\"12\" fill=\"{TINTE_2}\" transform=\"rotate(-90 18.00 {0})\">{1}</text>",
        k(mitte),
        xml(&ya.titel)
    );
    if x_beschriften {
        let mut letzte_kante = f64::NEG_INFINITY;
        for (v, name) in &xa.striche {
            if let Some(x) = r.px(xa, *v) {
                let halb = 0.5 * textbreite(name, 11.0);
                if x - halb < letzte_kante + 6.0 {
                    continue;
                }
                letzte_kante = x + halb;
                text(s, x, unten + 18.0, "middle", 11, TINTE_2, "", name);
            }
        }
        text(s, r.x + 0.5 * r.b, unten + 40.0, "middle", 12, TINTE_2, "", &xa.titel);
    }

    // Beschriftungen an Punkten: erste freie Lage rechts oben, links oben, rechts unten, links unten
    let mut belegt: Vec<(f64, f64, f64, f64)> = Vec::new();
    for marke in &feld.marken {
        // Einzelne Marker bleiben frei, sonst verdeckt eine Beschriftung den Punkt daneben.
        let Marke::Punkte { x, y, radius, .. } = marke else {
            continue;
        };
        if x.len() > 50 {
            continue;
        }
        for (vx, vy) in x.iter().zip(y) {
            if let (Some(px), Some(py)) = (r.px(xa, *vx), r.py(ya, *vy)) {
                belegt.push((px - radius - 1.0, py - radius - 1.0, px + radius + 1.0, py + radius + 1.0));
            }
        }
    }
    for marke in &feld.marken {
        let Marke::Text { x, y, text: inhalt } = marke else {
            continue;
        };
        if !xa.enthaelt(*x) {
            continue;
        }
        let (Some(px), Some(py)) = (r.px(xa, *x), r.py(ya, *y)) else {
            continue;
        };
        let py = py.clamp(r.y, unten);
        let b = textbreite(inhalt, 11.0) + 4.0;
        for (dx, dy, anker) in [(8.0, -8.0, "start"), (-8.0, -8.0, "end"), (8.0, 16.0, "start"), (-8.0, 16.0, "end")] {
            let x0 = if anker == "start" { px + dx } else { px + dx - b };
            let kasten = (x0, py + dy - 11.0, x0 + b, py + dy + 3.0);
            let im_feld = kasten.0 >= r.x && kasten.2 <= rechts && kasten.1 >= r.y && kasten.3 <= unten;
            let frei = belegt.iter().all(|o| kasten.2 < o.0 || kasten.0 > o.2 || kasten.3 < o.1 || kasten.1 > o.3);
            if im_feld && frei {
                belegt.push(kasten);
                text(
                    s,
                    px + dx,
                    py + dy,
                    anker,
                    11,
                    TINTE,
                    &format!(" stroke=\"{GRUND}\" stroke-width=\"3\" paint-order=\"stroke\" stroke-linejoin=\"round\""),
                    inhalt,
                );
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn achsen_haben_runde_striche() {
        let a = Achse::linear(0.0, 6.0, 1.0, 6, "dB");
        assert!(a.von <= -0.3 && a.bis >= 6.3);
        assert!(a.striche.iter().any(|(v, t)| *v == 0.0 && t == "0"));
        let fein = Achse::linear(0.0, 0.0, 0.002, 4, "dB");
        assert!(fein.striche.iter().any(|(_, t)| t == "0,0005" || t == "0,001"), "{:?}", fein.striche);
        let w = Achse::winkel(-170.0, 10.0, 10.0, 6, "Grad");
        assert!(w.striche.iter().any(|(_, t)| t == "−90"), "{:?}", w.striche);
        let f = Achse::frequenz(20.0, 20_000.0);
        let namen: Vec<&str> = f.striche.iter().map(|(_, t)| t.as_str()).collect();
        assert_eq!(namen, ["20", "50", "100", "200", "500", "1k", "2k", "5k", "10k", "20k"]);
        assert_eq!(f.lage(20.0), Some(0.0));
        assert_eq!(f.lage(0.0), None);
    }

    #[test]
    fn dichte_zuege_werden_ausgeduennt() {
        let zug: Vec<(f64, f64)> = (0..100_000).map(|i| (i as f64 * 0.01, ((i * 7919) % 101) as f64)).collect();
        let duenn = ausduennen(zug.clone());
        assert!(duenn.len() <= 4 * 2 * 1000 + 8, "{}", duenn.len());
        assert_eq!(duenn.first(), zug.first());
        assert_eq!(duenn.last(), zug.last());
    }
}
