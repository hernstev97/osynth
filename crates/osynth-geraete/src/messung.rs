//! Messhelfer für Tests, Beispiele und Messberichte der eigenen Geräte.
//!
//! Alles rechnet offline und darf Speicher reservieren; **nichts davon gehört in den
//! Audio-Thread**. Die Messfunktionen haben kein I/O, nur die Schreibhelfer am Ende
//! ([`csv_schreiben`], [`Json::schreiben`]).
//!
//! * Signale: [`Sinus`], [`sinus`], [`impuls`]
//! * Pegel: [`effektivwert`], [`spitze`], [`db`]
//! * Betrag und Phase bei einer Frequenz: [`zeiger`], [`uebertragung`] (Ausgleichsrechnung auf
//!   Sinus und Cosinus, also auch bei unganzen Periodenzahlen genau), [`frequenzgang`] aus einer
//!   Impulsantwort
//! * Verzerrung und Rauschen: [`thd_n`] (Grundton herausrechnen, Rest messen)
//! * Zipper: [`zipper_db`] (Energie außerhalb des Nutzbands bei einer Parameterfahrt)
//! * Spektrum: [`spektrum`]
use crate::eq::soll::Komplex;
use std::f64::consts::PI;
use std::fmt::Write as _;
use std::path::Path;

/// Sinus-Erzeuger mit durchlaufender Phase (in `f64`, Ausgabe `f32`).
#[derive(Clone, Debug)]
pub struct Sinus {
    phase: f64,
    schritt: f64,
    pub amplitude: f64,
}

impl Sinus {
    pub fn neu(frequenz: f64, abtastrate: f64, amplitude: f64) -> Sinus {
        Sinus { phase: 0.0, schritt: 2.0 * PI * frequenz / abtastrate, amplitude }
    }

    /// Frequenz ändern, die Phase läuft weiter.
    pub fn frequenz(&mut self, frequenz: f64, abtastrate: f64) {
        self.schritt = 2.0 * PI * frequenz / abtastrate;
    }

    pub fn fuellen(&mut self, aus: &mut [f32]) {
        for v in aus {
            *v = (self.amplitude * self.phase.sin()) as f32;
            self.phase += self.schritt;
            if self.phase > 2.0 * PI {
                self.phase -= 2.0 * PI;
            }
        }
    }
}

/// `n` Samples Sinus mit der Spitze `amplitude` (linear), Phase 0 am Anfang.
pub fn sinus(frequenz: f64, abtastrate: f64, amplitude: f64, n: usize) -> Vec<f32> {
    (0..n).map(|i| (amplitude * (2.0 * PI * frequenz * i as f64 / abtastrate).sin()) as f32).collect()
}

/// Einheitsimpuls der Höhe `hoehe` am Anfang, Länge `n`.
pub fn impuls(hoehe: f32, n: usize) -> Vec<f32> {
    let mut x = vec![0.0; n];
    if n > 0 {
        x[0] = hoehe;
    }
    x
}

/// Linear → dB (Amplitude), nach unten bei −600 dB begrenzt.
pub fn db(x: f64) -> f64 {
    20.0 * x.abs().max(1e-30).log10()
}

/// Effektivwert.
pub fn effektivwert(x: &[f32]) -> f64 {
    if x.is_empty() {
        return 0.0;
    }
    (x.iter().map(|v| *v as f64 * *v as f64).sum::<f64>() / x.len() as f64).sqrt()
}

/// Größter Betrag.
pub fn spitze(x: &[f32]) -> f64 {
    x.iter().fold(0.0f64, |m, v| m.max(v.abs() as f64))
}

/// Komplexe Amplitude `Z` des Anteils bei `frequenz`: `x[n] ≈ Re(Z·e^(jωn))`. Ein Sinus der
/// Spitze A mit Phase 0 ergibt `Z = −jA`. Kleinste Quadrate auf Sinus und Cosinus; die Länge
/// muss keine ganze Periodenzahl sein, sollte aber mehrere Perioden umfassen.
pub fn zeiger(x: &[f32], frequenz: f64, abtastrate: f64) -> Komplex {
    let (a, b) = sinus_cosinus(x, frequenz, abtastrate);
    Komplex::neu(a, -b)
}

/// Ausgleich `x ≈ a·cos(ωn) + b·sin(ωn)`.
fn sinus_cosinus(x: &[f32], frequenz: f64, abtastrate: f64) -> (f64, f64) {
    let w = 2.0 * PI * frequenz / abtastrate;
    let (mut cc, mut cs, mut ss, mut xc, mut xs) = (0.0, 0.0, 0.0, 0.0, 0.0);
    // Drehung statt sin/cos je Sample; alle 1024 Samples neu ansetzen (kein Weglaufen)
    let (dr, di) = (w.cos(), w.sin());
    let (mut c, mut s) = (1.0, 0.0);
    for (n, v) in x.iter().enumerate() {
        if n % 1024 == 0 {
            c = (w * n as f64).cos();
            s = (w * n as f64).sin();
        }
        let v = *v as f64;
        cc += c * c;
        cs += c * s;
        ss += s * s;
        xc += v * c;
        xs += v * s;
        (c, s) = (c * dr - s * di, s * dr + c * di);
    }
    let det = cc * ss - cs * cs;
    if det.abs() < 1e-12 * (cc * ss).abs().max(1e-300) {
        return (if cc > 0.0 { xc / cc } else { 0.0 }, 0.0);
    }
    ((xc * ss - xs * cs) / det, (xs * cc - xc * cs) / det)
}

/// Übertragung `aus/ein` bei `frequenz` (Betrag und Phase), beide Signale zeitgleich.
pub fn uebertragung(ein: &[f32], aus: &[f32], frequenz: f64, abtastrate: f64) -> Komplex {
    zeiger(aus, frequenz, abtastrate).durch(zeiger(ein, frequenz, abtastrate))
}

/// Was bleibt, wenn man den Anteil bei `frequenz` herausrechnet (Oberwellen, Rauschen,
/// Gleichanteil).
pub fn rest_ohne_ton(x: &[f32], frequenz: f64, abtastrate: f64) -> Vec<f64> {
    let (a, b) = sinus_cosinus(x, frequenz, abtastrate);
    let w = 2.0 * PI * frequenz / abtastrate;
    x.iter().enumerate().map(|(n, v)| *v as f64 - a * (w * n as f64).cos() - b * (w * n as f64).sin()).collect()
}

/// THD+N: Effektivwert des Rests geteilt durch den Effektivwert des Grundtons (linear).
/// In dB: `db(thd_n(..))`. Die `f32`-Schnittstelle selbst begrenzt das Ergebnis auf rund −150 dB.
pub fn thd_n(x: &[f32], frequenz: f64, abtastrate: f64) -> f64 {
    let (a, b) = sinus_cosinus(x, frequenz, abtastrate);
    let grund = ((a * a + b * b) / 2.0).sqrt();
    let rest = rest_ohne_ton(x, frequenz, abtastrate);
    let r = (rest.iter().map(|v| v * v).sum::<f64>() / rest.len().max(1) as f64).sqrt();
    if grund > 0.0 { r / grund } else { f64::INFINITY }
}

/// Frequenzgang aus einer Impulsantwort: komplexe Antwort bei jeder Frequenz in `frequenzen`
/// (zeitdiskrete Fourier-Transformation, beliebige Frequenzen). `hoehe` ist die Höhe des
/// Impulses, mit dem gemessen wurde.
pub fn frequenzgang(antwort: &[f32], hoehe: f64, frequenzen: &[f64], abtastrate: f64) -> Vec<Komplex> {
    frequenzen
        .iter()
        .map(|f| {
            let w = 2.0 * PI * f / abtastrate;
            let (dr, di) = (w.cos(), -w.sin());
            let (mut c, mut s) = (1.0, 0.0);
            let (mut re, mut im) = (0.0, 0.0);
            for (n, v) in antwort.iter().enumerate() {
                if n % 1024 == 0 {
                    c = (w * n as f64).cos();
                    s = -(w * n as f64).sin();
                }
                re += *v as f64 * c;
                im += *v as f64 * s;
                (c, s) = (c * dr - s * di, s * dr + c * di);
            }
            Komplex::neu(re / hoehe, im / hoehe)
        })
        .collect()
}

/// `n` Frequenzen in gleichen Tonschritten von `von` bis `bis` (beide eingeschlossen).
pub fn frequenzen_log(von: f64, bis: f64, n: usize) -> Vec<f64> {
    (0..n).map(|i| von * (bis / von).powf(i as f64 / (n.max(2) - 1) as f64)).collect()
}

/// Fenster mit sehr schnell fallenden Nebenkeulen (`sin⁸`): Abseits der Hauptkeule (ab rund
/// 20 Linien) liegt das Leck unter −160 dB.
fn fenster(n: usize) -> Vec<f64> {
    (0..n).map(|i| (PI * (i as f64 + 0.5) / n as f64).sin().powi(8)).collect()
}

/// Betragsspektrum (linear) der Linien `0 ..= n/2`, so normiert, dass ein Sinus der Spitze A
/// auf seiner Linie A ergibt. Linienabstand `abtastrate / x.len()`.
pub fn spektrum(x: &[f32]) -> Vec<f64> {
    let n = x.len();
    if n == 0 {
        return Vec::new();
    }
    let f = fenster(n);
    let summe: f64 = f.iter().sum();
    let mut puffer: Vec<rustfft::num_complex::Complex<f64>> = x.iter().zip(&f).map(|(v, w)| rustfft::num_complex::Complex::new(*v as f64 * w, 0.0)).collect();
    rustfft::FftPlanner::new().plan_fft_forward(n).process(&mut puffer);
    puffer[..=n / 2].iter().map(|c| 2.0 * c.norm() / summe).collect()
}

/// Zipper-Maß: Energie außerhalb des Bands `frequenz ± breite_hz`, bezogen auf die ganze
/// Energie, in dB. Für einen Sinus, der durch ein Gerät läuft, während ein Parameter fährt:
/// Die Fahrt selbst moduliert den Ton langsam (Seitenbänder nah am Ton, innerhalb der Breite);
/// was weiter weg liegt, ist Zipper-Geräusch (Stufen, Knacken). Ein reiner Sinus ergibt die
/// Messgrenze (unter −140 dB bei `f32`).
pub fn zipper_db(x: &[f32], frequenz: f64, abtastrate: f64, breite_hz: f64) -> f64 {
    let s = spektrum(x);
    if s.len() < 64 {
        return 0.0;
    }
    let linie = abtastrate / x.len() as f64;
    let halb = (breite_hz / linie).ceil().max(24.0);
    let mitte = frequenz / linie;
    let (mut innen, mut aussen) = (0.0, 0.0);
    for (i, v) in s.iter().enumerate() {
        if (i as f64 - mitte).abs() <= halb {
            innen += v * v;
        } else {
            aussen += v * v;
        }
    }
    10.0 * (aussen / (innen + aussen).max(1e-300)).max(1e-30).log10()
}

// ---------------------------------------------------------------------------
// Schreibhelfer
// ---------------------------------------------------------------------------

/// Tabelle als CSV schreiben (Punkt als Dezimalzeichen, Komma als Trenner). Legt den Ordner an.
pub fn csv_schreiben(pfad: &Path, kopf: &[&str], zeilen: &[Vec<f64>]) -> std::io::Result<()> {
    let mut s = kopf.join(",");
    s.push('\n');
    for z in zeilen {
        for (i, v) in z.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let _ = write!(s, "{v}");
        }
        s.push('\n');
    }
    if let Some(o) = pfad.parent() {
        std::fs::create_dir_all(o)?;
    }
    std::fs::write(pfad, s)
}

/// Kleiner JSON-Wert zum Schreiben von Messergebnissen.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Zahl(f64),
    Text(String),
    Liste(Vec<Json>),
    Objekt(Vec<(String, Json)>),
}

impl From<f64> for Json {
    fn from(v: f64) -> Json {
        Json::Zahl(v)
    }
}
impl From<usize> for Json {
    fn from(v: usize) -> Json {
        Json::Zahl(v as f64)
    }
}
impl From<bool> for Json {
    fn from(v: bool) -> Json {
        Json::Bool(v)
    }
}
impl From<&str> for Json {
    fn from(v: &str) -> Json {
        Json::Text(v.to_string())
    }
}
impl From<String> for Json {
    fn from(v: String) -> Json {
        Json::Text(v)
    }
}
impl From<Vec<f64>> for Json {
    fn from(v: Vec<f64>) -> Json {
        Json::Liste(v.into_iter().map(Json::Zahl).collect())
    }
}
impl From<Vec<Json>> for Json {
    fn from(v: Vec<Json>) -> Json {
        Json::Liste(v)
    }
}

impl Json {
    /// Objekt aus Paaren: `Json::objekt([("a", 1.0.into()), ("b", "x".into())])`.
    pub fn objekt<const N: usize>(paare: [(&str, Json); N]) -> Json {
        Json::Objekt(paare.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    /// Feld an ein Objekt anhängen (sonst geschieht nichts).
    pub fn dazu(&mut self, name: &str, wert: Json) {
        if let Json::Objekt(p) = self {
            p.push((name.to_string(), wert));
        }
    }

    /// Als Text, eingerückt.
    pub fn text(&self) -> String {
        let mut s = String::new();
        self.schreibe(&mut s, 0);
        s.push('\n');
        s
    }

    fn schreibe(&self, s: &mut String, tiefe: usize) {
        let ein = |s: &mut String, t: usize| s.push_str(&"  ".repeat(t));
        match self {
            Json::Null => s.push_str("null"),
            Json::Bool(b) => s.push_str(if *b { "true" } else { "false" }),
            Json::Zahl(v) => {
                if v.is_finite() {
                    let _ = write!(s, "{v}");
                } else {
                    s.push_str("null");
                }
            }
            Json::Text(t) => {
                s.push('"');
                for c in t.chars() {
                    match c {
                        '"' => s.push_str("\\\""),
                        '\\' => s.push_str("\\\\"),
                        '\n' => s.push_str("\\n"),
                        c if (c as u32) < 0x20 => {
                            let _ = write!(s, "\\u{:04x}", c as u32);
                        }
                        c => s.push(c),
                    }
                }
                s.push('"');
            }
            Json::Liste(l) => {
                // Listen aus Zahlen in einer Zeile, sonst je Eintrag eine
                if l.iter().all(|v| matches!(v, Json::Zahl(_) | Json::Null | Json::Bool(_))) {
                    s.push('[');
                    for (i, v) in l.iter().enumerate() {
                        if i > 0 {
                            s.push_str(", ");
                        }
                        v.schreibe(s, tiefe);
                    }
                    s.push(']');
                } else {
                    s.push_str("[\n");
                    for (i, v) in l.iter().enumerate() {
                        ein(s, tiefe + 1);
                        v.schreibe(s, tiefe + 1);
                        s.push_str(if i + 1 < l.len() { ",\n" } else { "\n" });
                    }
                    ein(s, tiefe);
                    s.push(']');
                }
            }
            Json::Objekt(p) => {
                s.push_str("{\n");
                for (i, (k, v)) in p.iter().enumerate() {
                    ein(s, tiefe + 1);
                    Json::Text(k.clone()).schreibe(s, 0);
                    s.push_str(": ");
                    v.schreibe(s, tiefe + 1);
                    s.push_str(if i + 1 < p.len() { ",\n" } else { "\n" });
                }
                ein(s, tiefe);
                s.push('}');
            }
        }
    }

    /// In eine Datei schreiben. Legt den Ordner an.
    pub fn schreiben(&self, pfad: &Path) -> std::io::Result<()> {
        if let Some(o) = pfad.parent() {
            std::fs::create_dir_all(o)?;
        }
        std::fs::write(pfad, self.text())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zeiger_misst_betrag_und_phase_auch_ohne_ganze_perioden() {
        let fs = 48_000.0;
        for (f, n) in [(1000.0, 4800), (997.3, 5000), (31.7, 9000), (19_999.0, 3001)] {
            let x: Vec<f32> = (0..n).map(|i| (0.5 * (2.0 * PI * f * i as f64 / fs + 0.7).sin()) as f32).collect();
            let z = zeiger(&x, f, fs);
            assert!((z.betrag() - 0.5).abs() < 1e-6, "{f}: Betrag {}", z.betrag());
            // 0,5·sin(ωn + 0,7) = Re(0,5·e^(j(ωn + 0,7 − π/2)))
            assert!((z.phase() - (0.7 - PI / 2.0)).abs() < 1e-6, "{f}: Phase {}", z.phase());
        }
        // Übertragung: halbe Amplitude, 90° nach
        let ein = sinus(440.0, fs, 0.8, 6000);
        let aus: Vec<f32> = (0..6000).map(|i| (0.4 * (2.0 * PI * 440.0 * i as f64 / fs - PI / 2.0).sin()) as f32).collect();
        let h = uebertragung(&ein, &aus, 440.0, fs);
        assert!((h.betrag() - 0.5).abs() < 1e-6 && (h.phase() + PI / 2.0).abs() < 1e-6, "{h:?}");
    }

    #[test]
    fn pegel() {
        let x = sinus(1000.0, 48_000.0, 1.0, 48_000);
        assert!((effektivwert(&x) - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-6);
        assert!((spitze(&x) - 1.0).abs() < 1e-6);
        assert!((db(0.5) + 6.0206).abs() < 1e-4);
        assert_eq!(effektivwert(&[]), 0.0);
    }

    #[test]
    fn thd_n_misst_oberwellen_und_die_grenze_der_schnittstelle() {
        let fs = 48_000.0;
        // reiner Sinus in f32: nur das Rundungsrauschen von f32
        let rein = sinus(1000.0, fs, 0.9, 48_000);
        assert!(db(thd_n(&rein, 1000.0, fs)) < -140.0, "{}", db(thd_n(&rein, 1000.0, fs)));
        // 1 % dritte Oberwelle: −40 dB
        let mit: Vec<f32> = (0..48_000)
            .map(|i| {
                let t = 2.0 * PI * 1000.0 * i as f64 / fs;
                (0.5 * t.sin() + 0.005 * (3.0 * t).sin()) as f32
            })
            .collect();
        assert!((db(thd_n(&mit, 1000.0, fs)) + 40.0).abs() < 0.01);
        // leise: bezogen auf den Grundton dasselbe
        let leise: Vec<f32> = mit.iter().map(|v| v * 1e-3).collect();
        assert!((db(thd_n(&leise, 1000.0, fs)) + 40.0).abs() < 0.01);
    }

    #[test]
    fn frequenzgang_eines_bekannten_filters() {
        // y[n] = x[n] + x[n−1]: |H| = 2·cos(ω/2), Phase −ω/2
        let fs = 48_000.0;
        let mut h = impuls(0.5, 64);
        h[1] = 0.5;
        let f = [0.0, 1000.0, 12_000.0, 23_000.0];
        for (f, z) in f.iter().zip(frequenzgang(&h, 0.5, &f, fs)) {
            let w = 2.0 * PI * f / fs;
            assert!((z.betrag() - 2.0 * (w / 2.0).cos()).abs() < 1e-12, "{f}");
            assert!((z.phase() + w / 2.0).abs() < 1e-9, "{f}");
        }
        let l = frequenzen_log(20.0, 20_000.0, 4);
        assert!((l[0] - 20.0).abs() < 1e-9 && (l[1] - 200.0).abs() < 1e-9 && (l[3] - 20_000.0).abs() < 1e-6);
    }

    #[test]
    fn zipper_trennt_glatte_fahrt_von_stufen() {
        let fs = 48_000.0;
        let n = 1 << 15;
        let ton = sinus(1000.0, fs, 0.5, n);
        assert!(zipper_db(&ton, 1000.0, fs, 200.0) < -140.0, "rein: {}", zipper_db(&ton, 1000.0, fs, 200.0));
        // Pegel fährt in einer halben Sekunde glatt von 1 auf 0,25
        let glatt: Vec<f32> = ton.iter().enumerate().map(|(i, v)| v * (1.0 - 0.75 * (i as f32 / n as f32))).collect();
        // dieselbe Fahrt in Stufen von 256 Samples
        let stufig: Vec<f32> = ton.iter().enumerate().map(|(i, v)| v * (1.0 - 0.75 * ((i / 256 * 256) as f32 / n as f32))).collect();
        let (g, s) = (zipper_db(&glatt, 1000.0, fs, 200.0), zipper_db(&stufig, 1000.0, fs, 200.0));
        assert!(g < -110.0, "glatt: {g}");
        assert!(s > -75.0 && s > g + 40.0, "stufig: {s}, glatt: {g}");
    }

    #[test]
    fn spektrum_ist_auf_die_spitze_normiert() {
        let fs = 48_000.0;
        let x = sinus(3000.0, fs, 0.25, 4096 * 2);
        let s = spektrum(&x);
        let linie = (3000.0 / (fs / x.len() as f64)).round() as usize;
        assert!((s[linie] - 0.25).abs() < 1e-3, "{}", s[linie]);
        assert!(s[linie + 200] < 1e-7);
    }

    #[test]
    fn json_und_csv() {
        let mut j = Json::objekt([("name", "Glocke".into()), ("werte", vec![1.0, -0.5].into()), ("ok", true.into()), ("nan", f64::NAN.into())]);
        j.dazu("innen", Json::Liste(vec![Json::objekt([("a", 1usize.into())])]));
        let t = j.text();
        assert!(t.contains("\"name\": \"Glocke\""), "{t}");
        assert!(t.contains("\"werte\": [1, -0.5]"));
        assert!(t.contains("\"nan\": null"));
        assert!(t.contains("\"a\": 1"));
        assert_eq!(Json::Text("a\"b\n".into()).text(), "\"a\\\"b\\n\"\n");
        let d = std::env::temp_dir().join(format!("osynth-messung-{}", std::process::id()));
        csv_schreiben(&d.join("t.csv"), &["f", "db"], &[vec![100.0, -3.0], vec![200.0, 0.5]]).unwrap();
        assert_eq!(std::fs::read_to_string(d.join("t.csv")).unwrap(), "f,db\n100,-3\n200,0.5\n");
        j.schreiben(&d.join("t.json")).unwrap();
        assert!(std::fs::read_to_string(d.join("t.json")).unwrap().starts_with("{\n  \"name\""));
        let _ = std::fs::remove_dir_all(&d);
    }
}
