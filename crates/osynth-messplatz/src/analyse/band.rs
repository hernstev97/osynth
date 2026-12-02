//! Verfahren 8: Zeitverhalten eines dynamischen Bands. Ein Messton mit festem Pegel läuft durch
//! den Kandidaten, ein Auslöser springt im Pegel; die Verstärkung des Messtons über der Zeit
//! entsteht durch Quadratur-Demodulation am Ausgang.
use super::zeitverhalten::{Stelle, sprung};
use super::{Traeger, rechts_abweichung};
use crate::aufnahme::{Abschnitt, Aufnahme, Ausloeser, AusloeserZiel};
use crate::db;
use crate::ergebnis::{Verlauf, Zeitverhalten};

/// Höchstens so viele Punkte hat der Verlauf in `daten.json`.
const VERLAUF_PUNKTE: usize = 4000;

/// Welcher Ausgang ausgewertet wird.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ausgang {
    Links,
    Rechts,
    Mitte,
    Seite,
}

/// Blick auf eine Aufnahme mit Kanal-Weg: Faktoren des Testsignals je Eingangskanal und der
/// Ausgang, der in `antwort.l` der abgeleiteten Aufnahme liegt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sicht {
    pub ein: [f64; 2],
    pub aus: Ausgang,
}

impl Sicht {
    /// Vorgabe ohne Kanal-Weg: beide Kanäle gleich, ausgewertet wird links.
    pub const LINKS: Sicht = Sicht { ein: [1.0, 1.0], aus: Ausgang::Links };
}

/// Amplitude des Tons mit der Periode des Messtons am Eingang, auf den sich die Verstärkung des
/// ausgewerteten Ausgangs in einem Abschnitt bezieht. Liegt dort am eigenen Eingang nichts
/// (Übersprechen), gilt der größere der beiden Eingangskanäle.
pub fn bezug(amplitude: f64, ausloeser: &Ausloeser, periode: usize, abschnitt: &Abschnitt, sicht: Sicht) -> f64 {
    let gleich = ausloeser.ziel == AusloeserZiel::Haupt && ausloeser.periode == periode;
    let c = if gleich { 1.0 } else { 0.0 };
    let [kl, kr] = ausloeser.kanal.anteile();
    let el = sicht.ein[0] * (amplitude + c * kl * abschnitt.amplitude);
    let er = sicht.ein[1] * (amplitude + c * kr * abschnitt.amplitude);
    let eigen = match sicht.aus {
        Ausgang::Links => el,
        Ausgang::Rechts => er,
        Ausgang::Mitte => (el + er) / 2.0,
        Ausgang::Seite => (el - er) / 2.0,
    }
    .abs();
    if eigen > 0.0 { eigen } else { el.abs().max(er.abs()) }
}

pub(super) fn auswerten(aufnahme: &Aufnahme, periode: usize, amplitude: f64, ausloeser: &Ausloeser, fenster: usize, abschnitte: &[Abschnitt], sicht: Sicht) -> Result<Zeitverhalten, String> {
    let fall = &aufnahme.fall;
    let fs = fall.abtastrate as f64;
    let latenz = fall.latenz_gemeldet as usize;
    let y = &aufnahme.antwort.l;
    let traeger = Traeger::neu(periode);
    let anfang = abschnitte[0].start;
    let ende = abschnitte[abschnitte.len() - 1].start + abschnitte[abschnitte.len() - 1].laenge;
    let w = fenster;

    // Laufende Summen von y[n + L] · e^(−j2π(n − anfang)/P)
    let anzahl = ende - anfang;
    let (mut s_re, mut s_im) = (Vec::with_capacity(anzahl + 1), Vec::with_capacity(anzahl + 1));
    let (mut re, mut im) = (0.0f64, 0.0f64);
    s_re.push(0.0);
    s_im.push(0.0);
    for i in 0..anzahl {
        let v = y[anfang + i + latenz] as f64;
        let r = i % periode;
        re += v * traeger.cos[r];
        im -= v * traeger.sin[r];
        s_re.push(re);
        s_im.push(im);
    }

    let bezuege: Vec<f64> = abschnitte.iter().map(|a| bezug(amplitude, ausloeser, periode, a, sicht)).collect();
    let abschnitt_von = |n: usize| abschnitte.iter().position(|a| n < a.start + a.laenge).unwrap_or(abschnitte.len() - 1);
    // Stützstellen je Abschnitt: Fenstermitte im Abschnitt und Fensterende nicht hinter seinem
    // Ende. Fenster, die in den nächsten Abschnitt reichen, sehen schon dessen Regelung; sie
    // stehen nur im Verlauf (`zwischen`).
    let mut stellen: Vec<Vec<Stelle>> = vec![Vec::new(); abschnitte.len()];
    let mut alle: Vec<Stelle> = Vec::new();
    for i in 0..=anzahl.saturating_sub(w) {
        if i + w > anzahl {
            break;
        }
        let n0 = anfang + i;
        let (erster, mitte, letzter) = (abschnitt_von(n0), abschnitt_von(n0 + w / 2), abschnitt_von(n0 + w - 1));
        let b = bezuege[mitte];
        // Fenster über einer Grenze, an der sich der Bezug ändert, entfallen
        if b <= 0.0 || bezuege[erster..=letzter].iter().any(|x| *x != b) {
            continue;
        }
        let (dre, dim) = (s_re[i + w] - s_re[i], s_im[i + w] - s_im[i]);
        let c = 2.0 / w as f64 * (dre * dre + dim * dim).sqrt();
        let stelle = Stelle { lage: n0 as f64 + w as f64 / 2.0, g_db: db(c / b) };
        alle.push(stelle);
        if letzter == mitte {
            stellen[mitte].push(stelle);
        }
    }

    let mut streuung_db = 0.0f64;
    for (a, st) in abschnitte.iter().zip(&stellen) {
        let schluss = (a.start + a.laenge - a.laenge / 10) as f64;
        let (mut kleinste, mut groesste) = (f64::INFINITY, f64::NEG_INFINITY);
        for s in st.iter().filter(|s| s.lage >= schluss) {
            kleinste = kleinste.min(s.g_db);
            groesste = groesste.max(s.g_db);
        }
        if groesste >= kleinste {
            streuung_db = streuung_db.max(groesste - kleinste);
        }
    }

    let mut spruenge = Vec::new();
    for i in 1..abschnitte.len() {
        spruenge.push(sprung(&abschnitte[i - 1], &abschnitte[i], &stellen[i - 1], &stellen[i], w as f64, "im letzten Fenster", fs)?);
    }

    let raster = alle.len().div_ceil(VERLAUF_PUNKTE).max(1);
    let verlauf = Verlauf { zeit_s: alle.iter().step_by(raster).map(|s| s.lage / fs).collect(), verstaerkung_db: alle.iter().step_by(raster).map(|s| s.g_db).collect() };
    Ok(Zeitverhalten {
        periode: periode as u32,
        frequenz_hz: fs / periode as f64,
        verfahren: "demodulation".into(),
        streuung_db,
        verlauf,
        spruenge,
        rechts_abweichung_dbfs: rechts_abweichung(&aufnahme.antwort),
    })
}
