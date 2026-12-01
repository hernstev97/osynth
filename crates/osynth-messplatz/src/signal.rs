//! Testsignale aus einem Plan (`docs/messplatz-verfahren.md`). Paket Analyse.
//!
//! Gerechnet wird in 64 Bit, erst das fertige Sample wird auf 32 Bit gerundet. Die Phase jedes
//! periodischen Signals entsteht aus einem ganzzahligen Rest (`n mod M`), damit gleiche Phasen
//! bitgleiche Samples ergeben und ein Ton im Messfenster wirklich periodisch ist.
use crate::aufnahme::Plan;
use std::f64::consts::PI;

/// Länge des Testsignals laut Plan in Samples, ohne die angehängte Stille für die Latenz.
pub fn laenge(plan: &Plan) -> usize {
    match plan {
        Plan::Impuls { vorlauf, laenge, .. } => vorlauf + laenge,
        Plan::Sweep { vorlauf, dauer, nachlauf, .. } => vorlauf + dauer + nachlauf,
        Plan::Ton { fenster, segmente } => segmente.iter().map(|s| s.start + s.einschwingen + fenster).max().unwrap_or(0),
        Plan::Kennlinie { segmente, .. } => segmente.iter().map(|s| s.start + s.einschwingen + s.fenster).max().unwrap_or(0),
        Plan::Sprung { abschnitte, .. } => abschnitte.iter().map(|a| a.start + a.laenge).max().unwrap_or(0),
    }
}

/// Prüft, ob der Plan die Bedingungen des Verfahrens einhält (Vielfache, ungerade Punkte,
/// lückenlose Folge). Der Fehlertext nennt die verletzte Bedingung.
pub fn pruefen(plan: &Plan) -> Result<(), String> {
    let endlich_positiv = |x: f64| x.is_finite() && x > 0.0;
    match plan {
        Plan::Impuls { hoehe, laenge, .. } => {
            if !hoehe.is_finite() || *hoehe == 0.0 {
                return Err(format!("Impuls: hoehe muss endlich und ungleich 0 sein (ist {hoehe})"));
            }
            if *laenge == 0 {
                return Err("Impuls: laenge muss mindestens 1 sein".into());
            }
        }
        Plan::Sweep { dauer, f_start, f_ende, amplitude, blende, .. } => {
            if *dauer < 2 {
                return Err(format!("Sweep: dauer muss mindestens 2 Samples sein (ist {dauer})"));
            }
            if !endlich_positiv(*f_start) || !endlich_positiv(*f_ende) || f_start == f_ende {
                return Err(format!("Sweep: f_start und f_ende müssen positiv und verschieden sein (sind {f_start} und {f_ende})"));
            }
            if !endlich_positiv(*amplitude) {
                return Err(format!("Sweep: amplitude muss positiv sein (ist {amplitude})"));
            }
            if 2 * blende > *dauer {
                return Err(format!("Sweep: zwei Blenden von {blende} Samples passen nicht in die Dauer {dauer}"));
            }
        }
        Plan::Ton { fenster, segmente } => {
            let m = *fenster;
            if m < 8 || !m.is_power_of_two() {
                return Err(format!("Ton: fenster muss eine Zweierpotenz ≥ 8 sein (ist {m})"));
            }
            if segmente.is_empty() {
                return Err("Ton: keine Segmente".into());
            }
            let mut ende_davor = 0usize;
            for (i, s) in segmente.iter().enumerate() {
                if s.einschwingen % m != 0 {
                    return Err(format!("Ton, Segment {i}: einschwingen {} ist kein Vielfaches des Fensters {m}", s.einschwingen));
                }
                if s.bin % 2 == 0 {
                    return Err(format!("Ton, Segment {i}: bin {} ist nicht ungerade", s.bin));
                }
                if s.bin >= m / 2 {
                    return Err(format!("Ton, Segment {i}: bin {} liegt nicht unter fenster/2 = {}", s.bin, m / 2));
                }
                if !endlich_positiv(s.amplitude) {
                    return Err(format!("Ton, Segment {i}: amplitude muss positiv sein (ist {})", s.amplitude));
                }
                if s.blende > s.einschwingen {
                    return Err(format!("Ton, Segment {i}: blende {} reicht ins Messfenster (einschwingen {})", s.blende, s.einschwingen));
                }
                if i > 0 && s.start < ende_davor {
                    return Err(format!("Ton, Segment {i}: start {} liegt vor dem Ende {ende_davor} des Segments davor", s.start));
                }
                ende_davor = s.start + s.einschwingen + m;
            }
        }
        Plan::Kennlinie { periode, segmente } => {
            let p = *periode;
            if p == 0 || p % 4 != 0 {
                return Err(format!("Kennlinie: periode {p} ist nicht durch 4 teilbar"));
            }
            if segmente.is_empty() {
                return Err("Kennlinie: keine Segmente".into());
            }
            let mut ende_davor = segmente[0].start;
            for (i, s) in segmente.iter().enumerate() {
                if s.start != ende_davor {
                    return Err(format!("Kennlinie, Segment {i}: start {} schließt nicht an das Ende {ende_davor} des Segments davor an", s.start));
                }
                if s.einschwingen % (2 * p) != 0 {
                    return Err(format!("Kennlinie, Segment {i}: einschwingen {} ist kein Vielfaches von 2·periode = {}", s.einschwingen, 2 * p));
                }
                if s.fenster == 0 || s.fenster % (2 * p) != 0 {
                    return Err(format!("Kennlinie, Segment {i}: fenster {} ist kein Vielfaches von 2·periode = {} (mindestens eines)", s.fenster, 2 * p));
                }
                if !endlich_positiv(s.amplitude) {
                    return Err(format!("Kennlinie, Segment {i}: amplitude muss positiv sein (ist {})", s.amplitude));
                }
                ende_davor = s.start + s.einschwingen + s.fenster;
            }
        }
        Plan::Sprung { periode, abschnitte } => {
            let p = *periode;
            if p == 0 || p % 4 != 0 {
                return Err(format!("Sprung: periode {p} ist nicht durch 4 teilbar"));
            }
            if abschnitte.is_empty() {
                return Err("Sprung: keine Abschnitte".into());
            }
            let mut ende_davor = abschnitte[0].start;
            for (i, a) in abschnitte.iter().enumerate() {
                if a.start != ende_davor {
                    return Err(format!("Sprung, Abschnitt {i}: start {} schließt nicht an das Ende {ende_davor} des Abschnitts davor an", a.start));
                }
                if a.laenge < 2 * p || a.laenge % p != 0 {
                    return Err(format!("Sprung, Abschnitt {i}: laenge {} ist kein Vielfaches der Periode {p} (mindestens zwei Perioden)", a.laenge));
                }
                if !endlich_positiv(a.amplitude) {
                    return Err(format!("Sprung, Abschnitt {i}: amplitude muss positiv sein (ist {})", a.amplitude));
                }
                ende_davor = a.start + a.laenge;
            }
        }
    }
    Ok(())
}

/// Einblendgewicht der halben Cosinus-Glocke: 0 bei n = 0, steigt bis knapp 1 bei n = blende − 1.
fn glocke(n: usize, blende: usize) -> f64 {
    0.5 * (1.0 - (PI * n as f64 / blende as f64).cos())
}

/// sin(2π · rest / periode) für rest = 0 … periode − 1.
fn sinus_tabelle(periode: usize) -> Vec<f64> {
    (0..periode).map(|r| (2.0 * PI * r as f64 / periode as f64).sin()).collect()
}

/// Testsignal (ein Kanal) laut Plan, dahinter `latenz` Samples Stille.
///
/// Bricht mit dem Text aus [`pruefen`] ab, wenn der Plan das Verfahren verletzt. Wer das nicht
/// will, ruft vorher [`pruefen`] auf (so macht es [`crate::messung::aufnehmen`]).
pub fn erzeugen(plan: &Plan, abtastrate: u32, latenz: u32) -> Vec<f32> {
    if let Err(e) = pruefen(plan) {
        panic!("ungültiger Plan: {e}");
    }
    assert!(abtastrate > 0, "Abtastrate 0");
    let mut x = vec![0.0f64; laenge(plan) + latenz as usize];
    match plan {
        Plan::Impuls { vorlauf, hoehe, .. } => {
            x[*vorlauf] = *hoehe;
        }
        Plan::Sweep { vorlauf, dauer, f_start, f_ende, amplitude, blende, .. } => {
            let t = *dauer as f64 / abtastrate as f64;
            let lnk = (f_ende / f_start).ln();
            let vorfaktor = 2.0 * PI * f_start * t / lnk;
            for n in 0..*dauer {
                let phase = vorfaktor * ((n as f64 / *dauer as f64 * lnk).exp() - 1.0);
                let mut wert = amplitude * phase.sin();
                if n < *blende {
                    wert *= glocke(n, *blende);
                }
                let rest = *dauer - 1 - n;
                if rest < *blende {
                    wert *= glocke(rest, *blende);
                }
                x[vorlauf + n] = wert;
            }
        }
        Plan::Ton { fenster, segmente } => {
            let m = *fenster;
            let tabelle = sinus_tabelle(m);
            for s in segmente {
                // (bin · n) mod M, fortlaufend geführt
                let mut rest = 0usize;
                for n in 0..s.einschwingen + m {
                    let mut wert = s.amplitude * tabelle[rest];
                    if n < s.blende {
                        wert *= glocke(n, s.blende);
                    }
                    x[s.start + n] = wert;
                    rest = (rest + s.bin) % m;
                }
            }
        }
        Plan::Kennlinie { periode, segmente } => {
            let tabelle = sinus_tabelle(*periode);
            let anfang = segmente[0].start;
            for s in segmente {
                for n in s.start..s.start + s.einschwingen + s.fenster {
                    x[n] = s.amplitude * tabelle[(n - anfang) % periode];
                }
            }
        }
        Plan::Sprung { periode, abschnitte } => {
            let tabelle = sinus_tabelle(*periode);
            let anfang = abschnitte[0].start;
            for a in abschnitte {
                for n in a.start..a.start + a.laenge {
                    x[n] = a.amplitude * tabelle[(n - anfang) % periode];
                }
            }
        }
    }
    x.into_iter().map(|v| v as f32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aufnahme::{Abschnitt, PegelSegment, TonSegment};

    #[test]
    fn impuls_sitzt_am_vorlauf() {
        let plan = Plan::Impuls { vorlauf: 5, hoehe: 0.25, laenge: 10 };
        let x = erzeugen(&plan, 48000, 3);
        assert_eq!(x.len(), 18);
        assert_eq!(x.iter().filter(|v| **v != 0.0).count(), 1);
        assert_eq!(x[5], 0.25);
    }

    #[test]
    fn ton_ist_im_fenster_periodisch() {
        let m = 1024;
        let plan = Plan::Ton { fenster: m, segmente: vec![TonSegment { start: 7, einschwingen: 2 * m, bin: 37, amplitude: 0.5, blende: 100 }] };
        let x = erzeugen(&plan, 48000, 0);
        assert_eq!(x.len(), 7 + 3 * m);
        assert_eq!(x[7], 0.0);
        // zweites und drittes Fenster sind bitgleich, das Messfenster beginnt bei Phase 0
        assert_eq!(&x[7 + m..7 + 2 * m], &x[7 + 2 * m..7 + 3 * m]);
        assert_eq!(x[7 + 2 * m], 0.0);
        // nach der Blende volle Amplitude: Maximum ist die Amplitude (bis auf die Lage der Stützstellen)
        let spitze = x[7 + 2 * m..].iter().fold(0.0f32, |a, v| a.max(v.abs()));
        assert!((spitze - 0.5).abs() < 1e-5, "{spitze}");
    }

    #[test]
    fn kennlinie_springt_im_nulldurchgang() {
        let p = 48;
        let plan = Plan::Kennlinie {
            periode: p,
            segmente: vec![
                PegelSegment { start: 10, einschwingen: 2 * p, fenster: 4 * p, amplitude: 0.1 },
                PegelSegment { start: 10 + 6 * p, einschwingen: 2 * p, fenster: 2 * p, amplitude: 0.5 },
            ],
        };
        let x = erzeugen(&plan, 48000, 5);
        assert_eq!(x.len(), 10 + 10 * p + 5);
        assert_eq!(x[10], 0.0);
        assert_eq!(x[10 + 6 * p], 0.0);
        assert_eq!(x[10 + p / 4], 0.1);
        assert_eq!(x[10 + 6 * p + p / 4], 0.5);
        assert!(x[..10].iter().all(|v| *v == 0.0));
        assert!(x[10 + 10 * p..].iter().all(|v| *v == 0.0));
    }

    #[test]
    fn sweep_beginnt_und_endet_bei_null() {
        let plan = Plan::Sweep { vorlauf: 4, dauer: 4800, f_start: 10.0, f_ende: 20000.0, amplitude: 0.25, blende: 480, nachlauf: 9 };
        let x = erzeugen(&plan, 48000, 0);
        assert_eq!(x.len(), 4 + 4800 + 9);
        assert_eq!(x[4], 0.0);
        assert_eq!(x[4 + 4799], 0.0);
        let spitze = x.iter().fold(0.0f32, |a, v| a.max(v.abs()));
        assert!(spitze <= 0.25 && spitze > 0.24, "{spitze}");
    }

    #[test]
    fn pruefen_nennt_den_verstoss() {
        let ton = |einschwingen, bin| Plan::Ton { fenster: 1024, segmente: vec![TonSegment { start: 0, einschwingen, bin, amplitude: 0.5, blende: 0 }] };
        assert!(pruefen(&ton(1024, 37)).is_ok());
        assert!(pruefen(&ton(1000, 37)).unwrap_err().contains("Vielfaches"));
        assert!(pruefen(&ton(1024, 38)).unwrap_err().contains("ungerade"));
        assert!(pruefen(&ton(1024, 513)).unwrap_err().contains("fenster/2"));
        let kenn = |periode, einschwingen, fenster| Plan::Kennlinie { periode, segmente: vec![PegelSegment { start: 0, einschwingen, fenster, amplitude: 0.5 }] };
        assert!(pruefen(&kenn(48, 96, 96)).is_ok());
        assert!(pruefen(&kenn(50, 100, 100)).unwrap_err().contains("durch 4"));
        assert!(pruefen(&kenn(48, 48, 96)).unwrap_err().contains("Vielfaches"));
        assert!(pruefen(&kenn(48, 96, 100)).unwrap_err().contains("Vielfaches"));
        let sprung = |periode, laenge| Plan::Sprung {
            periode,
            abschnitte: vec![Abschnitt { start: 0, laenge, amplitude: 0.1 }, Abschnitt { start: laenge, laenge, amplitude: 0.5 }],
        };
        assert!(pruefen(&sprung(48, 480)).is_ok());
        assert!(pruefen(&sprung(46, 460)).unwrap_err().contains("durch 4"));
        assert!(pruefen(&sprung(48, 500)).unwrap_err().contains("Vielfaches"));
        let luecke = Plan::Sprung { periode: 48, abschnitte: vec![Abschnitt { start: 0, laenge: 480, amplitude: 0.1 }, Abschnitt { start: 500, laenge: 480, amplitude: 0.5 }] };
        assert!(pruefen(&luecke).unwrap_err().contains("schließt nicht"));
    }
}
