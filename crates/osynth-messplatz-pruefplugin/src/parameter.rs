//! Parameter des Prüf-Plugins und ihre Abbildung auf eine [`Referenz`].
//!
//! Jedes Feld einer `Referenz` ist ein Parameter, dazu die Geräteart als gestufter Parameter.
//! Felder, die das eingestellte Gerät nicht hat, sind ohne Wirkung.
//!
//! ## Wertebereiche
//!
//! Der Host rechnet seine normierten Werte (0…1) mit `min + normiert · (max − min)` um. Damit
//! dabei kein Bit verloren geht, beginnen die Bereiche der nicht negativen Größen bei 0 und
//! enden auf einer Zweierpotenz: `normiert = wert / 2^k` und zurück sind dann exakt, für jeden
//! Wert. Die Ränder (f0 = 0, q = 0, ratio < 1 …) sind als Gerät ungültig; siehe
//! [`crate::Rechner`]. Die dB-Größen haben Bereiche mit negativem Anfang; exakt kommen dort die
//! Werte an, für die `wert − min` ohne Rundung darstellbar ist (alle Vielfachen von 2⁻⁴⁶ dB,
//! also jede übliche Einstellung wie 6, −12 oder 0,25, aber nicht etwa 20·log10(1,5)).
use osynth_messplatz::referenz::Referenz;

pub const PARAM_GERAET: u32 = 1;
pub const PARAM_F0: u32 = 2;
pub const PARAM_Q: u32 = 3;
pub const PARAM_GAIN_DB: u32 = 4;
pub const PARAM_ORDNUNG: u32 = 5;
pub const PARAM_SAMPLES: u32 = 6;
pub const PARAM_SCHWELLE: u32 = 7;
pub const PARAM_DRIVE: u32 = 8;
pub const PARAM_SCHWELLE_DB: u32 = 9;
pub const PARAM_RATIO: u32 = 10;
pub const PARAM_KNIE_DB: u32 = 11;
pub const PARAM_ATTACK_S: u32 = 12;
pub const PARAM_RELEASE_S: u32 = 13;
pub const PARAM_AUFHOLUNG_DB: u32 = 14;
pub const PARAM_PERIODE: u32 = 15;
/// Bandkompressor: Verzögerung des Kammfilters in Samples (0 = ohne)
pub const PARAM_KAMM: u32 = 16;
/// Bandkompressor: 1 = der Detektor hört auf den Neben-Eingang (Sidechain)
pub const PARAM_SIDECHAIN: u32 = 17;
/// Frequenzweiche: 0 Butterworth 2., 1 Linkwitz-Riley 2., 2 Linkwitz-Riley 4. Ordnung
pub const PARAM_TYP: u32 = 18;
/// Frequenzweiche: 0 tief, 1 hoch, 2 hoch gedreht, 3 Summe, 4 Summe mit gedrehtem Hochpass
pub const PARAM_ZWEIG: u32 = 19;

/// Anzahl der Parameter.
pub const ANZAHL: usize = 19;

/// Längste Verzögerung in Samples und längste Periode des Kompressors, die das Plugin annimmt
/// (Obergrenze der Parameter `samples` und `periode`). So viel Speicher je Kanal hält es vor.
pub const MAX_SAMPLES: u32 = 65536;

/// Werte der Geräteart (Parameter [`PARAM_GERAET`]), in der Reihenfolge von [`Referenz`].
pub const GERAET_DURCH: f64 = 0.0;
pub const GERAET_VERZOEGERUNG: f64 = 1.0;
pub const GERAET_GLOCKE: f64 = 2.0;
pub const GERAET_TIEFEN_SHELF: f64 = 3.0;
pub const GERAET_HOEHEN_SHELF: f64 = 4.0;
pub const GERAET_HOCHPASS: f64 = 5.0;
pub const GERAET_TIEFPASS: f64 = 6.0;
pub const GERAET_KUBIK: f64 = 7.0;
pub const GERAET_CLIP: f64 = 8.0;
pub const GERAET_TANH: f64 = 9.0;
pub const GERAET_KOMPRESSOR: f64 = 10.0;
pub const GERAET_BANDKOMPRESSOR: f64 = 11.0;
pub const GERAET_LIN_FIR: f64 = 12.0;
pub const GERAET_WEICHE: f64 = 13.0;

/// Anzeigename und JSON-Name (`geraet`) je Geräteart, Index = Wert des Parameters.
pub const GERAETE: [(&str, &str); 14] = [
    ("Durchleitung", "durch"),
    ("Verzögerung", "verzoegerung"),
    ("Glocke", "glocke"),
    ("Tiefen-Shelf", "tiefen_shelf"),
    ("Höhen-Shelf", "hoehen_shelf"),
    ("Hochpass", "hochpass"),
    ("Tiefpass", "tiefpass"),
    ("Kubik", "kubik"),
    ("Clip", "clip"),
    ("Tanh", "tanh"),
    ("Kompressor", "kompressor"),
    ("Bandkompressor", "bandkompressor"),
    ("Linearphasiger Tiefpass", "lin_fir"),
    ("Frequenzweiche", "weiche"),
];

/// Beschreibung eines Parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParamBeschreibung {
    pub id: u32,
    /// Name wie das Feld der [`Referenz`] im JSON
    pub name: &'static str,
    pub min: f64,
    pub max: f64,
    pub standard: f64,
    /// ganzzahlig: der Wert wird auf die nächste ganze Zahl gerundet
    pub gestuft: bool,
    /// Einheit in der Anzeige, leer wenn keine
    pub einheit: &'static str,
}

const fn p(id: u32, name: &'static str, min: f64, max: f64, standard: f64, gestuft: bool, einheit: &'static str) -> ParamBeschreibung {
    ParamBeschreibung { id, name, min, max, standard, gestuft, einheit }
}

/// Alle Parameter, Index = ID − 1.
pub const PARAMETER: [ParamBeschreibung; ANZAHL] = [
    p(PARAM_GERAET, "geraet", 0.0, 13.0, GERAET_DURCH, true, ""),
    p(PARAM_F0, "f0", 0.0, 65536.0, 1000.0, false, "Hz"),
    p(PARAM_Q, "q", 0.0, 64.0, std::f64::consts::FRAC_1_SQRT_2, false, ""),
    p(PARAM_GAIN_DB, "gain_db", -64.0, 64.0, 0.0, false, "dB"),
    p(PARAM_ORDNUNG, "ordnung", 1.0, 8.0, 2.0, true, ""),
    p(PARAM_SAMPLES, "samples", 0.0, MAX_SAMPLES as f64, 0.0, true, "Samples"),
    p(PARAM_SCHWELLE, "schwelle", 0.0, 4.0, 0.5, false, ""),
    p(PARAM_DRIVE, "drive", 0.0, 128.0, 1.0, false, ""),
    p(PARAM_SCHWELLE_DB, "schwelle_db", -128.0, 0.0, -18.0, false, "dB"),
    p(PARAM_RATIO, "ratio", 0.0, 1024.0, 4.0, false, ": 1"),
    p(PARAM_KNIE_DB, "knie_db", 0.0, 64.0, 6.0, false, "dB"),
    p(PARAM_ATTACK_S, "attack_s", 0.0, 16.0, 0.01, false, "s"),
    p(PARAM_RELEASE_S, "release_s", 0.0, 16.0, 0.1, false, "s"),
    p(PARAM_AUFHOLUNG_DB, "aufholung_db", -64.0, 64.0, 0.0, false, "dB"),
    p(PARAM_PERIODE, "periode", 0.0, MAX_SAMPLES as f64, 48.0, true, "Samples"),
    p(PARAM_KAMM, "kamm", 0.0, MAX_SAMPLES as f64, 0.0, true, "Samples"),
    p(PARAM_SIDECHAIN, "sidechain", 0.0, 1.0, 0.0, true, ""),
    p(PARAM_TYP, "typ", 0.0, 2.0, 2.0, true, ""),
    p(PARAM_ZWEIG, "zweig", 0.0, 4.0, 0.0, true, ""),
];

/// Die Werte aller Parameter (natürliche Werte, nicht normiert), Index = ID − 1.
pub type Werte = [f64; ANZAHL];

/// Beschreibung zu einer Parameter-ID.
pub fn beschreibung(id: u32) -> Option<&'static ParamBeschreibung> {
    PARAMETER.get((id as usize).wrapping_sub(1))
}

/// Die Werkseinstellung: Durchleitung.
pub fn standardwerte() -> Werte {
    let mut w = [0.0; ANZAHL];
    for (w, b) in w.iter_mut().zip(&PARAMETER) {
        *w = b.standard;
    }
    w
}

/// Wert in den Bereich des Parameters bringen, gestufte Parameter auf ganze Zahlen runden.
/// `None` für unbekannte IDs und für NaN.
pub fn begrenzen(id: u32, wert: f64) -> Option<f64> {
    let b = beschreibung(id)?;
    if wert.is_nan() {
        return None;
    }
    let w = wert.clamp(b.min, b.max);
    Some(if b.gestuft { (w + 0.5).floor().clamp(b.min, b.max) } else { w })
}

/// Natürlicher Wert zu einem normierten, so wie der Plugin-Host umrechnet:
/// `min + normiert · (max − min)`, danach begrenzt und bei gestuften Parametern gerundet.
pub fn natuerlich(id: u32, normiert: f64) -> Option<f64> {
    let b = beschreibung(id)?;
    begrenzen(id, b.min + normiert.clamp(0.0, 1.0) * (b.max - b.min))
}

/// Normierter Wert (0…1), der beim Host wieder `wert` ergibt. Für die Bereiche, die bei 0
/// beginnen, ist das für jeden Wert im Bereich exakt; sonst sucht die Funktion unter den
/// Nachbarn von `(wert − min) / (max − min)` einen, der exakt abbildet, und nimmt andernfalls
/// den nächstliegenden. Ob es exakt ist, sagt `natuerlich(id, normiert) == wert`.
pub fn normiert(id: u32, wert: f64) -> Option<f64> {
    let b = beschreibung(id)?;
    let ziel = begrenzen(id, wert)?;
    let spanne = b.max - b.min;
    let mitte = ((ziel - b.min) / spanne).clamp(0.0, 1.0);
    let abbild = |n: f64| b.min + n * spanne;
    let mut bester = mitte;
    let (mut unten, mut oben) = (mitte, mitte);
    for _ in 0..=4 {
        for n in [unten, oben] {
            if (0.0..=1.0).contains(&n) {
                if abbild(n) == ziel {
                    return Some(n);
                }
                if (abbild(n) - ziel).abs() < (abbild(bester) - ziel).abs() {
                    bester = n;
                }
            }
        }
        unten = unten.next_down();
        oben = oben.next_up();
    }
    Some(bester)
}

/// Die Beschreibung des Geräts, das diese Parameterwerte ergeben. Ganzzahlige Felder werden
/// gerundet. Ob das Gerät gültig ist, entscheidet erst `Referenz::pruefen` mit der Abtastrate.
pub fn referenz_aus_werten(w: &Werte) -> Referenz {
    let v = |id: u32| w[id as usize - 1];
    let ganz = |id: u32| (v(id) + 0.5).floor().clamp(0.0, u32::MAX as f64) as u32;
    let (f0, q, gain_db) = (v(PARAM_F0), v(PARAM_Q), v(PARAM_GAIN_DB));
    match ganz(PARAM_GERAET) {
        1 => Referenz::Verzoegerung { samples: ganz(PARAM_SAMPLES) },
        2 => Referenz::Glocke { f0, q, gain_db },
        3 => Referenz::TiefenShelf { f0, q, gain_db },
        4 => Referenz::HoehenShelf { f0, q, gain_db },
        5 => Referenz::Hochpass { f0, ordnung: ganz(PARAM_ORDNUNG) },
        6 => Referenz::Tiefpass { f0, ordnung: ganz(PARAM_ORDNUNG) },
        7 => Referenz::Kubik,
        8 => Referenz::Clip { schwelle: v(PARAM_SCHWELLE) },
        9 => Referenz::Tanh { drive: v(PARAM_DRIVE) },
        10 => Referenz::Kompressor {
            schwelle_db: v(PARAM_SCHWELLE_DB),
            ratio: v(PARAM_RATIO),
            knie_db: v(PARAM_KNIE_DB),
            attack_s: v(PARAM_ATTACK_S),
            release_s: v(PARAM_RELEASE_S),
            aufholung_db: v(PARAM_AUFHOLUNG_DB),
            periode: ganz(PARAM_PERIODE),
        },
        11 => Referenz::Bandkompressor {
            schwelle_db: v(PARAM_SCHWELLE_DB),
            ratio: v(PARAM_RATIO),
            knie_db: v(PARAM_KNIE_DB),
            attack_s: v(PARAM_ATTACK_S),
            release_s: v(PARAM_RELEASE_S),
            periode: ganz(PARAM_PERIODE),
            kamm: ganz(PARAM_KAMM),
            sidechain: ganz(PARAM_SIDECHAIN) == 1,
        },
        12 => Referenz::LinFir { f0, samples: ganz(PARAM_SAMPLES) },
        13 => Referenz::Weiche { f0, typ: ganz(PARAM_TYP), zweig: ganz(PARAM_ZWEIG) },
        _ => Referenz::Durch,
    }
}

/// Die Parameter, die ein Gerät einstellen: Geräteart und seine Felder, als (ID, natürlicher
/// Wert). In dieser Reihenfolge als Ereignisse am selben Sample geschickt, entsteht genau
/// dieses Gerät.
pub fn einstellung(r: &Referenz) -> Vec<(u32, f64)> {
    match *r {
        Referenz::Durch => vec![(PARAM_GERAET, GERAET_DURCH)],
        Referenz::Verzoegerung { samples } => vec![(PARAM_GERAET, GERAET_VERZOEGERUNG), (PARAM_SAMPLES, samples as f64)],
        Referenz::Glocke { f0, q, gain_db } => vec![(PARAM_GERAET, GERAET_GLOCKE), (PARAM_F0, f0), (PARAM_Q, q), (PARAM_GAIN_DB, gain_db)],
        Referenz::TiefenShelf { f0, q, gain_db } => vec![(PARAM_GERAET, GERAET_TIEFEN_SHELF), (PARAM_F0, f0), (PARAM_Q, q), (PARAM_GAIN_DB, gain_db)],
        Referenz::HoehenShelf { f0, q, gain_db } => vec![(PARAM_GERAET, GERAET_HOEHEN_SHELF), (PARAM_F0, f0), (PARAM_Q, q), (PARAM_GAIN_DB, gain_db)],
        Referenz::Hochpass { f0, ordnung } => vec![(PARAM_GERAET, GERAET_HOCHPASS), (PARAM_F0, f0), (PARAM_ORDNUNG, ordnung as f64)],
        Referenz::Tiefpass { f0, ordnung } => vec![(PARAM_GERAET, GERAET_TIEFPASS), (PARAM_F0, f0), (PARAM_ORDNUNG, ordnung as f64)],
        Referenz::Kubik => vec![(PARAM_GERAET, GERAET_KUBIK)],
        Referenz::Clip { schwelle } => vec![(PARAM_GERAET, GERAET_CLIP), (PARAM_SCHWELLE, schwelle)],
        Referenz::Tanh { drive } => vec![(PARAM_GERAET, GERAET_TANH), (PARAM_DRIVE, drive)],
        Referenz::Kompressor { schwelle_db, ratio, knie_db, attack_s, release_s, aufholung_db, periode } => vec![
            (PARAM_GERAET, GERAET_KOMPRESSOR),
            (PARAM_SCHWELLE_DB, schwelle_db),
            (PARAM_RATIO, ratio),
            (PARAM_KNIE_DB, knie_db),
            (PARAM_ATTACK_S, attack_s),
            (PARAM_RELEASE_S, release_s),
            (PARAM_AUFHOLUNG_DB, aufholung_db),
            (PARAM_PERIODE, periode as f64),
        ],
        Referenz::Bandkompressor { schwelle_db, ratio, knie_db, attack_s, release_s, periode, kamm, sidechain } => vec![
            (PARAM_GERAET, GERAET_BANDKOMPRESSOR),
            (PARAM_SCHWELLE_DB, schwelle_db),
            (PARAM_RATIO, ratio),
            (PARAM_KNIE_DB, knie_db),
            (PARAM_ATTACK_S, attack_s),
            (PARAM_RELEASE_S, release_s),
            (PARAM_PERIODE, periode as f64),
            (PARAM_KAMM, kamm as f64),
            (PARAM_SIDECHAIN, if sidechain { 1.0 } else { 0.0 }),
        ],
        Referenz::LinFir { f0, samples } => vec![(PARAM_GERAET, GERAET_LIN_FIR), (PARAM_F0, f0), (PARAM_SAMPLES, samples as f64)],
        Referenz::Weiche { f0, typ, zweig } => vec![(PARAM_GERAET, GERAET_WEICHE), (PARAM_F0, f0), (PARAM_TYP, typ as f64), (PARAM_ZWEIG, zweig as f64)],
    }
}

/// Parameterwerte, die genau dieses Gerät ergeben: Werkseinstellung, darüber Geräteart und
/// Felder. Fehler, wenn ein Feld außerhalb des Bereichs seines Parameters liegt (dann ließe sich
/// die Beschreibung nicht exakt als Parameter halten).
pub fn werte_aus_referenz(r: &Referenz) -> Result<Werte, String> {
    let mut w = standardwerte();
    for (id, wert) in einstellung(r) {
        let b = beschreibung(id).expect("einstellung nennt nur bekannte Parameter");
        if !(wert >= b.min && wert <= b.max) {
            return Err(format!("{} = {wert} liegt außerhalb des Bereichs des Prüf-Plugins ({} bis {})", b.name, b.min, b.max));
        }
        w[id as usize - 1] = wert;
    }
    Ok(w)
}

/// Anzeige eines natürlichen Werts („1000 Hz“, „+6 dB“, „Glocke“). Die Zahl steht so da, dass
/// [`wert_aus_text`] sie auf das Bit genau zurückliest.
pub fn text(id: u32, wert: f64, aus: &mut impl std::fmt::Write) -> std::fmt::Result {
    let Some(b) = beschreibung(id) else { return Err(std::fmt::Error) };
    if id == PARAM_GERAET {
        let i = begrenzen(id, wert).unwrap_or(0.0) as usize;
        return aus.write_str(GERAETE[i.min(GERAETE.len() - 1)].0);
    }
    if b.einheit == "dB" {
        write!(aus, "{wert:+}")?;
    } else {
        write!(aus, "{wert}")?;
    }
    if !b.einheit.is_empty() {
        write!(aus, " {}", b.einheit)?;
    }
    Ok(())
}

/// Anzeige als `String` (für Tests und Berichte).
pub fn text_string(id: u32, wert: f64) -> String {
    let mut s = String::new();
    let _ = text(id, wert, &mut s);
    s
}

/// Natürlicher Wert aus einer Anzeige: die Zahl am Anfang, die Einheit dahinter ist egal
/// („1000 Hz“, „1e3“, „+6 dB“, „4:1“, „0,5“). Die Geräteart nimmt Anzeigenamen, JSON-Namen
/// oder Nummer. Der Wert wird wie jeder Parameterwert begrenzt und gerundet.
pub fn wert_aus_text(id: u32, text: &str) -> Option<f64> {
    beschreibung(id)?;
    let t = text.trim();
    if id == PARAM_GERAET
        && let Some(i) = GERAETE.iter().position(|(anzeige, json)| anzeige.to_lowercase() == t.to_lowercase() || *json == t.to_lowercase())
    {
        return Some(i as f64);
    }
    // Zahl am Anfang: Vorzeichen, Ziffern, Punkt oder Komma, Exponent
    let mut ende = 0;
    let bytes = t.as_bytes();
    while ende < bytes.len() {
        let c = bytes[ende];
        let zahlzeichen = c.is_ascii_digit() || c == b'.' || c == b',';
        let vorzeichen = (c == b'+' || c == b'-') && (ende == 0 || matches!(bytes[ende - 1], b'e' | b'E'));
        let exponent = (c == b'e' || c == b'E') && ende > 0 && bytes.get(ende + 1).is_some_and(|n| n.is_ascii_digit() || *n == b'+' || *n == b'-');
        if !(zahlzeichen || vorzeichen || exponent) {
            break;
        }
        ende += 1;
    }
    let zahl: f64 = t[..ende].replace(',', ".").parse().ok()?;
    begrenzen(id, zahl)
}
