//! JSON schreiben und lesen, so dass jede f64-Zahl exakt zurückkommt.
//!
//! **Schreiben.** `serde_json` liefert die Feldreihenfolge der Typen und die kürzeste eindeutige
//! Darstellung jeder Zahl. Dieser Text wird hier neu gesetzt: Objekte eingerückt, Reihen aus
//! einfachen Werten in einer Zeile, Einträge einer Reihe aus flachen Objekten (ein Oberton, ein
//! Punkt der Kennlinie) je eine Zeile. Die Zahlen bleiben Zeichen für Zeichen, wie `serde_json`
//! sie geschrieben hat.
//!
//! **Lesen.** `serde_json` liest Gleitkommazahlen ohne das Merkmal `float_roundtrip` nicht
//! exakt (etwa jede zehnte Zahl kommt um ein Bit daneben zurück). Deshalb liest dieses Modul den
//! Text selbst und wandelt Zahlen mit `str::parse::<f64>` um, das richtig rundet. Die Typen
//! werden weiter über ihre `Deserialize`-Ableitung gefüllt.
use serde::Serialize;
use serde::de::value::{Error as WertFehler, MapAccessDeserializer, MapDeserializer, SeqDeserializer};
use serde::de::{DeserializeOwned, Deserializer, Error as _, IntoDeserializer, Visitor};

/// JSON als Baum. Zahlen bleiben Text, die Reihenfolge der Felder bleibt erhalten.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Wert {
    Null,
    Bool(bool),
    Zahl(String),
    Text(String),
    Reihe(Vec<Wert>),
    Objekt(Vec<(String, Wert)>),
}

impl Wert {
    fn einfach(&self) -> bool {
        !matches!(self, Wert::Reihe(_) | Wert::Objekt(_))
    }
    /// Objekt, dessen Werte alle einfach sind (passt in eine Zeile).
    fn flach(&self) -> bool {
        matches!(self, Wert::Objekt(felder) if felder.iter().all(|(_, w)| w.einfach()))
    }
}

/// Wert als JSON-Text: lesbar eingerückt, Zahlenreihen in einer Zeile, mit Zeilenende am Schluss.
pub(crate) fn text<T: Serialize>(wert: &T) -> Result<String, String> {
    let knapp = serde_json::to_string(wert).map_err(|e| format!("JSON schreiben: {e}"))?;
    let baum = parsen(&knapp)?;
    let mut aus = String::with_capacity(knapp.len() + knapp.len() / 4);
    setzen(&baum, 0, &mut aus);
    aus.push('\n');
    Ok(aus)
}

/// JSON-Text in einen Typ lesen, Zahlen exakt.
pub(crate) fn lesen<T: DeserializeOwned>(text: &str) -> Result<T, String> {
    let baum = parsen(text)?;
    T::deserialize(baum).map_err(|e| e.to_string())
}

fn einruecken(tiefe: usize, aus: &mut String) {
    for _ in 0..tiefe {
        aus.push_str("  ");
    }
}

fn zeichenkette(s: &str, aus: &mut String) {
    // serde_json maskiert Anführungszeichen, Rückstrich und Steuerzeichen.
    aus.push_str(&serde_json::to_string(s).expect("Zeichenkette lässt sich immer schreiben"));
}

fn setzen_zeile(w: &Wert, aus: &mut String) {
    match w {
        Wert::Null => aus.push_str("null"),
        Wert::Bool(b) => aus.push_str(if *b { "true" } else { "false" }),
        Wert::Zahl(z) => aus.push_str(z),
        Wert::Text(s) => zeichenkette(s, aus),
        Wert::Reihe(r) => {
            aus.push('[');
            for (i, e) in r.iter().enumerate() {
                if i > 0 {
                    aus.push_str(", ");
                }
                setzen_zeile(e, aus);
            }
            aus.push(']');
        }
        Wert::Objekt(felder) => {
            aus.push('{');
            for (i, (name, e)) in felder.iter().enumerate() {
                if i > 0 {
                    aus.push_str(", ");
                }
                zeichenkette(name, aus);
                aus.push_str(": ");
                setzen_zeile(e, aus);
            }
            aus.push('}');
        }
    }
}

fn setzen(w: &Wert, tiefe: usize, aus: &mut String) {
    match w {
        Wert::Reihe(r) if !r.is_empty() && !r.iter().all(Wert::einfach) => {
            aus.push_str("[\n");
            for (i, e) in r.iter().enumerate() {
                einruecken(tiefe + 1, aus);
                if e.flach() {
                    setzen_zeile(e, aus);
                } else {
                    setzen(e, tiefe + 1, aus);
                }
                aus.push_str(if i + 1 < r.len() { ",\n" } else { "\n" });
            }
            einruecken(tiefe, aus);
            aus.push(']');
        }
        Wert::Objekt(felder) if !felder.is_empty() => {
            aus.push_str("{\n");
            for (i, (name, e)) in felder.iter().enumerate() {
                einruecken(tiefe + 1, aus);
                zeichenkette(name, aus);
                aus.push_str(": ");
                setzen(e, tiefe + 1, aus);
                aus.push_str(if i + 1 < felder.len() { ",\n" } else { "\n" });
            }
            einruecken(tiefe, aus);
            aus.push('}');
        }
        _ => setzen_zeile(w, aus),
    }
}

// ---------------------------------------------------------------------------------------------
// Lesen
// ---------------------------------------------------------------------------------------------

const TIEFE_MAX: usize = 64;

struct Leser<'a> {
    b: &'a [u8],
    i: usize,
}

/// JSON-Text in einen Baum lesen.
pub(crate) fn parsen(text: &str) -> Result<Wert, String> {
    let mut l = Leser { b: text.as_bytes(), i: 0 };
    let w = l.wert(0)?;
    l.leer();
    if l.i != l.b.len() {
        return Err(l.fehler("Text nach dem Ende des JSON-Werts"));
    }
    Ok(w)
}

impl Leser<'_> {
    fn fehler(&self, was: &str) -> String {
        let zeile = 1 + self.b[..self.i.min(self.b.len())].iter().filter(|&&c| c == b'\n').count();
        format!("JSON: {was} (Zeile {zeile})")
    }
    fn leer(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\n' | b'\r' | b'\t') {
            self.i += 1;
        }
    }
    fn wort(&mut self, wort: &str, w: Wert) -> Result<Wert, String> {
        if self.b[self.i..].starts_with(wort.as_bytes()) {
            self.i += wort.len();
            Ok(w)
        } else {
            Err(self.fehler("unbekanntes Wort"))
        }
    }
    fn wert(&mut self, tiefe: usize) -> Result<Wert, String> {
        if tiefe > TIEFE_MAX {
            return Err(self.fehler("zu tief verschachtelt"));
        }
        self.leer();
        match self.b.get(self.i).copied() {
            None => Err(self.fehler("unerwartetes Ende")),
            Some(b'n') => self.wort("null", Wert::Null),
            Some(b't') => self.wort("true", Wert::Bool(true)),
            Some(b'f') => self.wort("false", Wert::Bool(false)),
            Some(b'"') => Ok(Wert::Text(self.zeichenkette()?)),
            Some(b'[') => {
                self.i += 1;
                let mut r = Vec::new();
                self.leer();
                if self.b.get(self.i) == Some(&b']') {
                    self.i += 1;
                    return Ok(Wert::Reihe(r));
                }
                loop {
                    r.push(self.wert(tiefe + 1)?);
                    self.leer();
                    match self.b.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b']') => {
                            self.i += 1;
                            return Ok(Wert::Reihe(r));
                        }
                        _ => return Err(self.fehler("in einer Reihe fehlt „,“ oder „]“")),
                    }
                }
            }
            Some(b'{') => {
                self.i += 1;
                let mut felder = Vec::new();
                self.leer();
                if self.b.get(self.i) == Some(&b'}') {
                    self.i += 1;
                    return Ok(Wert::Objekt(felder));
                }
                loop {
                    self.leer();
                    if self.b.get(self.i) != Some(&b'"') {
                        return Err(self.fehler("Feldname erwartet"));
                    }
                    let name = self.zeichenkette()?;
                    self.leer();
                    if self.b.get(self.i) != Some(&b':') {
                        return Err(self.fehler("nach dem Feldnamen fehlt „:“"));
                    }
                    self.i += 1;
                    let w = self.wert(tiefe + 1)?;
                    felder.push((name, w));
                    self.leer();
                    match self.b.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {
                            self.i += 1;
                            return Ok(Wert::Objekt(felder));
                        }
                        _ => return Err(self.fehler("in einem Objekt fehlt „,“ oder „}“")),
                    }
                }
            }
            Some(b'-' | b'0'..=b'9') => self.zahl(),
            Some(_) => Err(self.fehler("unerwartetes Zeichen")),
        }
    }
    fn ziffern(&mut self) -> usize {
        let anfang = self.i;
        while self.i < self.b.len() && self.b[self.i].is_ascii_digit() {
            self.i += 1;
        }
        self.i - anfang
    }
    fn zahl(&mut self) -> Result<Wert, String> {
        let anfang = self.i;
        if self.b.get(self.i) == Some(&b'-') {
            self.i += 1;
        }
        let ganz = self.i;
        if self.ziffern() == 0 || (self.b[ganz] == b'0' && self.i - ganz > 1) {
            return Err(self.fehler("ungültige Zahl"));
        }
        if self.b.get(self.i) == Some(&b'.') {
            self.i += 1;
            if self.ziffern() == 0 {
                return Err(self.fehler("ungültige Zahl"));
            }
        }
        if matches!(self.b.get(self.i), Some(b'e' | b'E')) {
            self.i += 1;
            if matches!(self.b.get(self.i), Some(b'+' | b'-')) {
                self.i += 1;
            }
            if self.ziffern() == 0 {
                return Err(self.fehler("ungültige Zahl"));
            }
        }
        // Nur ASCII, also gültiges UTF-8.
        Ok(Wert::Zahl(String::from_utf8_lossy(&self.b[anfang..self.i]).into_owned()))
    }
    fn hex4(&mut self) -> Result<u32, String> {
        let t = self.b.get(self.i..self.i + 4).ok_or_else(|| self.fehler("unvollständiges \\u"))?;
        let s = std::str::from_utf8(t).map_err(|_| self.fehler("ungültiges \\u"))?;
        let v = u32::from_str_radix(s, 16).map_err(|_| self.fehler("ungültiges \\u"))?;
        self.i += 4;
        Ok(v)
    }
    fn zeichenkette(&mut self) -> Result<String, String> {
        self.i += 1; // öffnendes Anführungszeichen
        let mut aus: Vec<u8> = Vec::new();
        loop {
            let c = *self.b.get(self.i).ok_or_else(|| self.fehler("Zeichenkette ohne Ende"))?;
            self.i += 1;
            match c {
                b'"' => break,
                b'\\' => {
                    let e = *self.b.get(self.i).ok_or_else(|| self.fehler("Zeichenkette ohne Ende"))?;
                    self.i += 1;
                    let z = match e {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => {
                            let mut v = self.hex4()?;
                            if (0xD800..0xDC00).contains(&v) {
                                if self.b.get(self.i..self.i + 2) != Some(b"\\u") {
                                    return Err(self.fehler("halbes Ersatzzeichenpaar"));
                                }
                                self.i += 2;
                                let tief = self.hex4()?;
                                if !(0xDC00..0xE000).contains(&tief) {
                                    return Err(self.fehler("ungültiges Ersatzzeichenpaar"));
                                }
                                v = 0x10000 + ((v - 0xD800) << 10) + (tief - 0xDC00);
                            }
                            char::from_u32(v).ok_or_else(|| self.fehler("ungültiges Zeichen in \\u"))?
                        }
                        _ => return Err(self.fehler("unbekannte Maskierung")),
                    };
                    let mut puffer = [0u8; 4];
                    aus.extend_from_slice(z.encode_utf8(&mut puffer).as_bytes());
                }
                0..=0x1f => return Err(self.fehler("Steuerzeichen in einer Zeichenkette")),
                _ => aus.push(c),
            }
        }
        String::from_utf8(aus).map_err(|_| self.fehler("ungültiges UTF-8"))
    }
}

// ---------------------------------------------------------------------------------------------
// Baum → Typ (serde)
// ---------------------------------------------------------------------------------------------

impl<'de> IntoDeserializer<'de, WertFehler> for Wert {
    type Deserializer = Wert;
    fn into_deserializer(self) -> Wert {
        self
    }
}

impl<'de> Deserializer<'de> for Wert {
    type Error = WertFehler;

    fn deserialize_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value, WertFehler> {
        match self {
            Wert::Null => v.visit_unit(),
            Wert::Bool(b) => v.visit_bool(b),
            Wert::Zahl(z) => {
                if !z.contains(['.', 'e', 'E']) {
                    if let Ok(u) = z.parse::<u64>() {
                        return v.visit_u64(u);
                    }
                    if let Ok(i) = z.parse::<i64>() {
                        return v.visit_i64(i);
                    }
                }
                let f: f64 = z.parse().map_err(|_| WertFehler::custom(format!("ungültige Zahl „{z}“")))?;
                if !f.is_finite() {
                    return Err(WertFehler::custom(format!("Zahl „{z}“ ist zu groß")));
                }
                v.visit_f64(f)
            }
            Wert::Text(s) => v.visit_string(s),
            Wert::Reihe(r) => {
                let mut folge = SeqDeserializer::new(r.into_iter());
                let wert = v.visit_seq(&mut folge)?;
                folge.end()?;
                Ok(wert)
            }
            Wert::Objekt(felder) => {
                let mut zuordnung = MapDeserializer::new(felder.into_iter());
                let wert = v.visit_map(&mut zuordnung)?;
                zuordnung.end()?;
                Ok(wert)
            }
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, v: V) -> Result<V::Value, WertFehler> {
        match self {
            Wert::Null => v.visit_none(),
            anderes => v.visit_some(anderes),
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(self, _: &'static str, v: V) -> Result<V::Value, WertFehler> {
        v.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(self, name: &'static str, varianten: &'static [&'static str], v: V) -> Result<V::Value, WertFehler> {
        match self {
            Wert::Text(s) => v.visit_enum(s.into_deserializer()),
            Wert::Objekt(felder) => MapAccessDeserializer::new(MapDeserializer::new(felder.into_iter())).deserialize_enum(name, varianten, v),
            _ => Err(WertFehler::custom(format!("für {name} wird ein Name oder ein Objekt erwartet"))),
        }
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf
        unit unit_struct seq tuple tuple_struct map struct identifier ignored_any
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zahlen_kommen_exakt_zurueck() {
        let mut s: u64 = 0x1234_5678_9abc_def1;
        let mut reihe = vec![0.0, -0.0, f64::MIN_POSITIVE, 5e-324, f64::MAX, -400.0, 0.1, 1e21, 1e-7];
        for _ in 0..20_000 {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            reihe.push(f64::from_bits(s));
            reihe.push((s >> 11) as f64 / (1u64 << 53) as f64 * 200.0 - 100.0);
        }
        reihe.retain(|x| x.is_finite());
        let t = text(&reihe).unwrap();
        let zurueck: Vec<f64> = lesen(&t).unwrap();
        assert_eq!(reihe.len(), zurueck.len());
        for (a, b) in reihe.iter().zip(&zurueck) {
            assert_eq!(a.to_bits(), b.to_bits(), "{a:e}");
        }
    }

    #[test]
    fn satz_ist_lesbar_und_kompakt() {
        #[derive(serde::Serialize)]
        struct Punkt {
            x: f64,
            n: Option<u32>,
        }
        #[derive(serde::Serialize)]
        struct Probe {
            name: String,
            reihe: Vec<f64>,
            leer: Vec<f64>,
            punkte: Vec<Punkt>,
            tief: Vec<Vec<u32>>,
        }
        let p = Probe {
            name: "a\"b\n€".into(),
            reihe: vec![1.0, -0.5, 1e-9],
            leer: vec![],
            punkte: vec![Punkt { x: 1.5, n: None }, Punkt { x: 2.0, n: Some(3) }],
            tief: vec![vec![1, 2], vec![]],
        };
        let t = text(&p).unwrap();
        let soll = "{\n  \"name\": \"a\\\"b\\n€\",\n  \"reihe\": [1.0, -0.5, 1e-9],\n  \"leer\": [],\n  \"punkte\": [\n    {\"x\": 1.5, \"n\": null},\n    {\"x\": 2.0, \"n\": 3}\n  ],\n  \"tief\": [\n    [1, 2],\n    []\n  ]\n}\n";
        assert_eq!(t, soll);
        // Der gesetzte Text ist gültiges JSON mit demselben Inhalt.
        let a: serde_json::Value = serde_json::from_str(&t).unwrap();
        let b = serde_json::to_value(&p).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn kaputtes_json_ist_ein_fehler() {
        for t in ["", "{", "[1,]", "{\"a\" 1}", "01", "1.", "\"a", "[1] 2", "nul", "{\"a\":1,}", "\"\\ud800\""] {
            assert!(parsen(t).is_err(), "{t}");
        }
        assert_eq!(parsen(" [ ] ").unwrap(), Wert::Reihe(vec![]));
        assert_eq!(parsen("\"\\ud83c\\udfb9\\u00e4\"").unwrap(), Wert::Text("🎹ä".into()));
    }
}
