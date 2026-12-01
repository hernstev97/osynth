//! Namen für Kopien: eine Regel für alles, was dupliziert wird (Spuren seit OSY-9, Muster seit
//! Stevens Antwort st-o-04 vom 1.12.2026).

/// Name einer Kopie: „Bass“ → „Bass (Kopie)“; gibt es den schon: „Bass (Kopie 2)“, „Bass
/// (Kopie 3)“ … Aus einer Kopie wird keine Kopie der Kopie („Bass (Kopie)“ → „Bass (Kopie 2)“).
/// `vergeben` sagt, ob ein Name schon benutzt ist.
pub fn kopie_name(name: &str, vergeben: impl Fn(&str) -> bool) -> String {
    let basis = match name.rfind(" (Kopie") {
        Some(i) if name.ends_with(')') => &name[..i],
        _ => name,
    };
    let erst = format!("{basis} (Kopie)");
    if !vergeben(&erst) {
        return erst;
    }
    (2..).map(|k| format!("{basis} (Kopie {k})")).find(|n| !vergeben(n)).expect("unendlich viele Namen")
}

#[cfg(test)]
mod tests {
    use super::kopie_name;

    #[test]
    fn kopie_zaehlt_und_stapelt_nicht() {
        let da = ["Beat A", "Beat A (Kopie)", "Beat A (Kopie 2)"];
        let vergeben = |bis: usize| move |n: &str| da[..bis].contains(&n);
        assert_eq!(kopie_name("Beat A", vergeben(1)), "Beat A (Kopie)");
        assert_eq!(kopie_name("Beat A", vergeben(2)), "Beat A (Kopie 2)");
        assert_eq!(kopie_name("Beat A", vergeben(3)), "Beat A (Kopie 3)");
        // aus einer Kopie wird keine Kopie der Kopie
        assert_eq!(kopie_name("Beat A (Kopie)", vergeben(2)), "Beat A (Kopie 2)");
        assert_eq!(kopie_name("Beat A (Kopie 2)", vergeben(3)), "Beat A (Kopie 3)");
        // eine Klammer, die keine Kopie meint, bleibt Teil des Namens
        assert_eq!(kopie_name("Beat (live)", |_| false), "Beat (live) (Kopie)");
        assert_eq!(kopie_name("Muster 3", |_| false), "Muster 3 (Kopie)");
    }
}
