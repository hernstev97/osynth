//! Zahlen für Berichte und Bilder: Dezimalkomma, echtes Minuszeichen, feste Stellenzahl.
use crate::DB_BODEN;

/// Zahl mit fester Zahl von Nachkommastellen. Aus „−0,00“ wird „0,00“.
pub(crate) fn dez(x: f64, stellen: usize) -> String {
    if !x.is_finite() {
        return "–".into();
    }
    let s = format!("{:.*}", stellen, x.abs());
    let null = s.bytes().all(|c| c == b'0' || c == b'.');
    let s = s.replace('.', ",");
    if x < 0.0 && !null { format!("−{s}") } else { s }
}

/// Wie [`dez`], positive Werte mit „+“.
pub(crate) fn dez_vz(x: f64, stellen: usize) -> String {
    let s = dez(x, stellen);
    let null = s.chars().all(|c| c == '0' || c == ',');
    if x > 0.0 && !null { format!("+{s}") } else { s }
}

/// Pegel oder Verhältnis in dB. Der Boden (−400) heißt im Bericht „digital null“.
pub(crate) fn db(x: f64, stellen: usize) -> String {
    if x <= DB_BODEN + 1e-9 { "digital null".into() } else { dez(x, stellen) }
}

fn hoch(e: i32) -> String {
    const ZIFFERN: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    let mut s = String::new();
    if e < 0 {
        s.push('⁻');
    }
    for c in e.unsigned_abs().to_string().bytes() {
        s.push(ZIFFERN[(c - b'0') as usize]);
    }
    s
}

/// Abweichung mit drei Nachkommastellen; sehr kleine Werte als Zehnerpotenz („3,2·10⁻⁹“),
/// exakt null als „0“.
pub(crate) fn fein(x: f64) -> String {
    if !x.is_finite() {
        return "–".into();
    }
    if x == 0.0 {
        return "0".into();
    }
    let a = x.abs();
    if a >= 0.0005 {
        return dez(x, 3);
    }
    let mut e = a.log10().floor() as i32;
    let mut m = a / 10f64.powi(e);
    if format!("{m:.1}") == "10.0" {
        m /= 10.0;
        e += 1;
    }
    format!("{}{}·10{}", if x < 0.0 { "−" } else { "" }, dez(m, 1), hoch(e))
}

/// Frequenz in Hz mit sinnvoller Stellenzahl („20,51 Hz“, „1012,5 Hz“, „19912 Hz“).
pub(crate) fn hz(f: f64) -> String {
    let stellen = if f.abs() < 100.0 {
        2
    } else if f.abs() < 10_000.0 {
        1
    } else {
        0
    };
    format!("{} Hz", dez(f, stellen))
}

/// Frequenz knapp für Namen und Legenden („997 Hz“, „5,0 kHz“).
pub(crate) fn hz_kurz(f: f64) -> String {
    if f.abs() < 1000.0 { format!("{} Hz", dez(f, 0)) } else { format!("{} kHz", dez(f / 1000.0, 1)) }
}

/// Zeit mit passender Einheit („250 µs“, „12,3 ms“, „1,20 s“).
pub(crate) fn zeit(s: f64) -> String {
    if !s.is_finite() {
        return "–".into();
    }
    let a = s.abs();
    if a < 0.000_999_5 {
        format!("{} µs", dez(s * 1e6, 0))
    } else if a < 0.009_999_5 {
        format!("{} ms", dez(s * 1e3, 2))
    } else if a < 0.999_95 {
        format!("{} ms", dez(s * 1e3, 1))
    } else {
        format!("{} s", dez(s, 2))
    }
}

/// Zeichen, die in einer Markdown-Tabelle stören, entschärfen.
pub(crate) fn md(s: &str) -> String {
    s.replace('|', "\\|").replace(['\n', '\r'], " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schreibweisen() {
        assert_eq!(dez(-1.255, 2), "−1,25");
        assert_eq!(dez(-0.001, 2), "0,00");
        assert_eq!(dez(f64::NAN, 2), "–");
        assert_eq!(dez_vz(6.0, 1), "+6,0");
        assert_eq!(dez_vz(0.0, 1), "0,0");
        assert_eq!(db(-400.0, 1), "digital null");
        assert_eq!(fein(0.0), "0");
        assert_eq!(fein(0.5), "0,500");
        assert_eq!(fein(-3.2e-9), "−3,2·10⁻⁹");
        assert_eq!(fein(9.99e-5), "1,0·10⁻⁴");
        assert_eq!(hz(1012.5), "1012,5 Hz");
        assert_eq!(hz_kurz(997.0), "997 Hz");
        assert_eq!(zeit(0.0123), "12,3 ms");
        assert_eq!(zeit(0.00025), "250 µs");
        assert_eq!(zeit(1.2), "1,20 s");
    }
}
