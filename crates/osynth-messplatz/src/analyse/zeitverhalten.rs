//! Verfahren 5: Zeitverhalten bei Pegelsprüngen.
use super::{Traeger, rechts_abweichung};
use crate::aufnahme::{Abschnitt, Aufnahme};
use crate::db;
use crate::ergebnis::{Sprung, Verlauf, Zeitverhalten};

/// Stützstellen sind nur Samples, deren Testsignal mindestens so groß ist (Anteil der Amplitude).
const STUETZ_ANTEIL: f64 = 0.25;
/// Bis zu dieser Streuung rechnen die Kennzahlen mit dem punktweisen Verlauf.
const STREUUNG_GRENZE_DB: f64 = 0.01;
/// Unter dieser Pegeländerung bleiben die Zeiten eines Sprungs leer.
const MIN_AENDERUNG_DB: f64 = 0.1;

/// Eine Stützstelle der Verstärkung: Lage in Samples ab Anfang der Aufnahme, Verstärkung in dB.
#[derive(Clone, Copy)]
pub(super) struct Stelle {
    pub lage: f64,
    pub g_db: f64,
}

pub(super) fn auswerten(aufnahme: &Aufnahme, periode: usize, abschnitte: &[Abschnitt]) -> Result<Zeitverhalten, String> {
    let fall = &aufnahme.fall;
    let fs = fall.abtastrate as f64;
    let latenz = fall.latenz_gemeldet as usize;
    let x = &aufnahme.stimulus.l;
    let y = &aufnahme.antwort.l;
    let traeger = Traeger::neu(periode);

    let mut punktweise: Vec<Vec<Stelle>> = Vec::new();
    let mut getragen: Vec<Vec<Stelle>> = Vec::new();
    let mut streuung_db = 0.0f64;
    for a in abschnitte {
        let ende = a.start + a.laenge;
        let grenze = STUETZ_ANTEIL * a.amplitude;
        let stellen: Vec<Stelle> = (a.start..ende)
            .filter(|n| (x[*n] as f64).abs() >= grenze)
            .map(|n| Stelle { lage: n as f64, g_db: db((y[n + latenz] as f64 / x[n] as f64).abs()) })
            .collect();
        let schluss = (ende - a.laenge / 10) as f64;
        let (mut kleinste, mut groesste) = (f64::INFINITY, f64::NEG_INFINITY);
        for s in stellen.iter().filter(|s| s.lage >= schluss) {
            kleinste = kleinste.min(s.g_db);
            groesste = groesste.max(s.g_db);
        }
        if groesste >= kleinste {
            streuung_db = streuung_db.max(groesste - kleinste);
        }
        punktweise.push(stellen);

        let mut fenster = Vec::new();
        let mut n0 = a.start;
        while n0 + periode <= ende {
            let c = traeger.amplitude(&y[n0 + latenz..n0 + latenz + periode]);
            fenster.push(Stelle { lage: (n0 + periode / 2) as f64, g_db: db(c / a.amplitude) });
            n0 += periode / 4;
        }
        getragen.push(fenster);
    }

    let nimmt_punktweise = streuung_db <= STREUUNG_GRENZE_DB;
    let stellen = if nimmt_punktweise { &punktweise } else { &getragen };
    let mut spruenge = Vec::new();
    for i in 1..abschnitte.len() {
        spruenge.push(sprung(&abschnitte[i - 1], &abschnitte[i], &stellen[i - 1], &stellen[i], 2.0 * periode as f64, "in den letzten zwei Perioden", fs)?);
    }

    let verlauf = Verlauf {
        zeit_s: getragen.iter().flatten().map(|s| s.lage / fs).collect(),
        verstaerkung_db: getragen.iter().flatten().map(|s| s.g_db).collect(),
    };
    Ok(Zeitverhalten {
        periode: periode as u32,
        frequenz_hz: fs / periode as f64,
        verfahren: if nimmt_punktweise { "punktweise" } else { "traeger" }.into(),
        streuung_db,
        verlauf,
        spruenge,
        rechts_abweichung_dbfs: rechts_abweichung(&aufnahme.antwort),
    })
}

/// Mittel der dB-Werte aller Stützstellen ab `ab` (Lage in Samples).
fn mittel_ab(stellen: &[Stelle], ab: f64) -> Option<f64> {
    let (mut summe, mut anzahl) = (0.0f64, 0usize);
    for s in stellen.iter().filter(|s| s.lage >= ab) {
        summe += s.g_db;
        anzahl += 1;
    }
    (anzahl > 0).then(|| summe / anzahl as f64)
}

/// Erste Stützstelle mit Fortschritt ≥ `schwelle` und die Lage des Durchgangs, linear zwischen
/// ihr und der Stützstelle davor. Vor der ersten Stützstelle des Abschnitts gilt der Sprung
/// selbst als Stützstelle mit Fortschritt 0.
fn durchgang(fortschritt: &[(f64, f64)], lage_sprung: f64, schwelle: f64) -> Option<(usize, f64)> {
    let mut davor = (lage_sprung, 0.0f64);
    for (i, &(lage, p)) in fortschritt.iter().enumerate() {
        if p >= schwelle {
            let (lage_davor, p_davor) = davor;
            let genau = if p_davor < schwelle && p > p_davor { lage_davor + (schwelle - p_davor) / (p - p_davor) * (lage - lage_davor) } else { lage };
            return Some((i, genau));
        }
        davor = (lage, p);
    }
    None
}

/// Kennzahlen eines Sprungs aus den Stützstellen des alten und des neuen Abschnitts. `spanne`
/// ist die Länge in Samples, über die Anfangs- und Endwert gemittelt werden (`spanne_text` für
/// die Fehlermeldung).
pub(super) fn sprung(alt: &Abschnitt, neu: &Abschnitt, stellen_alt: &[Stelle], stellen_neu: &[Stelle], spanne: f64, spanne_text: &str, fs: f64) -> Result<Sprung, String> {
    let lage_sprung = neu.start as f64;
    let ende = (neu.start + neu.laenge) as f64;
    let fehlt = |wo: &str| format!("Sprung bei Sample {}: keine Stützstelle {spanne_text} {wo}", neu.start);
    let g_start_db = mittel_ab(stellen_alt, lage_sprung - spanne).ok_or_else(|| fehlt("vor dem Sprung"))?;
    let g_ende_db = mittel_ab(stellen_neu, ende - spanne).ok_or_else(|| fehlt("des neuen Abschnitts"))?;
    let aenderung = g_ende_db - g_start_db;

    let richtung = if aenderung > 0.0 {
        1.0
    } else if aenderung < 0.0 {
        -1.0
    } else {
        0.0
    };
    let ueberschwingen_db = stellen_neu.iter().fold(0.0f64, |g, s| g.max(richtung * (s.g_db - g_ende_db)));

    let mut ergebnis = Sprung {
        zeit_s: lage_sprung / fs,
        von_dbfs: db(alt.amplitude),
        nach_dbfs: db(neu.amplitude),
        g_start_db,
        g_ende_db,
        t63_s: None,
        t10_90_s: None,
        tau_s: None,
        tau_r2: None,
        ueberschwingen_db,
    };
    if aenderung.abs() < MIN_AENDERUNG_DB {
        return Ok(ergebnis);
    }

    let fortschritt: Vec<(f64, f64)> = stellen_neu.iter().map(|s| (s.lage, (s.g_db - g_start_db) / aenderung)).collect();
    ergebnis.t63_s = durchgang(&fortschritt, lage_sprung, 1.0 - (-1.0f64).exp()).map(|(_, lage)| (lage - lage_sprung) / fs);
    let p10 = durchgang(&fortschritt, lage_sprung, 0.1);
    let p90 = durchgang(&fortschritt, lage_sprung, 0.9);
    if let (Some((i10, lage10)), Some((i90, lage90))) = (p10, p90) {
        ergebnis.t10_90_s = Some((lage90 - lage10) / fs);
        // Gerade durch ln |g − Ende| über der Zeit ab dem Sprung
        let punkte: Vec<(f64, f64)> = stellen_neu[i10..=i90]
            .iter()
            .filter(|s| s.g_db != g_ende_db)
            .map(|s| ((s.lage - lage_sprung) / fs, (s.g_db - g_ende_db).abs().ln()))
            .collect();
        if punkte.len() >= 3 {
            let n = punkte.len() as f64;
            let t_mittel = punkte.iter().map(|p| p.0).sum::<f64>() / n;
            let l_mittel = punkte.iter().map(|p| p.1).sum::<f64>() / n;
            let (mut s_tt, mut s_tl, mut s_ll) = (0.0f64, 0.0f64, 0.0f64);
            for (t, l) in &punkte {
                s_tt += (t - t_mittel) * (t - t_mittel);
                s_tl += (t - t_mittel) * (l - l_mittel);
                s_ll += (l - l_mittel) * (l - l_mittel);
            }
            if s_tt > 0.0 && s_ll > 0.0 {
                let steigung = s_tl / s_tt;
                let rest: f64 = punkte.iter().map(|(t, l)| l - l_mittel - steigung * (t - t_mittel)).map(|r| r * r).sum();
                let tau = -1.0 / steigung;
                let r2 = 1.0 - rest / s_ll;
                if steigung < 0.0 && tau.is_finite() && r2.is_finite() {
                    ergebnis.tau_s = Some(tau);
                    ergebnis.tau_r2 = Some(r2);
                }
            }
        }
    }
    Ok(ergebnis)
}
