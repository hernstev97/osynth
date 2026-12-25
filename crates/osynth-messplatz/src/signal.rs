//! Testsignale aus einem Plan (`docs/messplatz-verfahren.md`). Paket Analyse.
//!
//! Gerechnet wird in 64 Bit, erst das fertige Sample wird auf 32 Bit gerundet. Die Phase jedes
//! periodischen Signals entsteht aus einem ganzzahligen Rest (`n mod M`), damit gleiche Phasen
//! bitgleiche Samples ergeben und ein Ton im Messfenster wirklich periodisch ist.
use crate::aufnahme::{AusloeserZiel, Plan, Quelle, Stereo, TonSegment};
use std::f64::consts::PI;

/// Länge des Testsignals laut Plan in Samples, ohne die angehängte Stille für die Latenz.
pub fn laenge(plan: &Plan) -> usize {
    match plan {
        Plan::Impuls { vorlauf, laenge, .. } => vorlauf + laenge,
        Plan::Sweep { vorlauf, dauer, nachlauf, .. } => vorlauf + dauer + nachlauf,
        Plan::Ton { fenster, segmente } => segmente.iter().map(|s| s.start + s.einschwingen + fenster).max().unwrap_or(0),
        Plan::Kennlinie { segmente, .. } => segmente.iter().map(|s| s.start + s.einschwingen + s.fenster).max().unwrap_or(0),
        Plan::Sprung { abschnitte, .. } | Plan::Band { abschnitte, .. } => abschnitte.iter().map(|a| a.start + a.laenge).max().unwrap_or(0),
        Plan::Vorecho { vorlauf, laenge, .. } => vorlauf + laenge,
        Plan::Spitzen { quelle, .. } | Plan::Lautheit { quelle, .. } => quelle.laenge(),
        Plan::Aliasprofil { fenster, segmente } => segmente.iter().map(|s| s.start + s.einschwingen + fenster).max().unwrap_or(0),
        Plan::Zweiton { fenster, einschwingen, .. } => einschwingen + fenster,
        Plan::Edc { vorlauf, laenge, .. } => vorlauf + laenge,
    }
}

/// Größter gemeinsamer Teiler.
pub fn ggt(a: usize, b: usize) -> usize {
    if b == 0 { a } else { ggt(b, a % b) }
}

/// Kleinstes gemeinsames Vielfaches.
pub fn kgv(a: usize, b: usize) -> usize {
    if a == 0 || b == 0 { 0 } else { a / ggt(a, b) * b }
}

fn pruefen_toene(name: &str, m: usize, segmente: &[TonSegment]) -> Result<(), String> {
    let endlich_positiv = |x: f64| x.is_finite() && x > 0.0;
    if m < 8 || !m.is_power_of_two() {
        return Err(format!("{name}: fenster muss eine Zweierpotenz ≥ 8 sein (ist {m})"));
    }
    if segmente.is_empty() {
        return Err(format!("{name}: keine Segmente"));
    }
    let mut ende_davor = 0usize;
    for (i, s) in segmente.iter().enumerate() {
        if s.einschwingen % m != 0 {
            return Err(format!("{name}, Segment {i}: einschwingen {} ist kein Vielfaches des Fensters {m}", s.einschwingen));
        }
        if s.bin % 2 == 0 {
            return Err(format!("{name}, Segment {i}: bin {} ist nicht ungerade", s.bin));
        }
        if s.bin >= m / 2 {
            return Err(format!("{name}, Segment {i}: bin {} liegt nicht unter fenster/2 = {}", s.bin, m / 2));
        }
        if !endlich_positiv(s.amplitude) {
            return Err(format!("{name}, Segment {i}: amplitude muss positiv sein (ist {})", s.amplitude));
        }
        if s.blende > s.einschwingen {
            return Err(format!("{name}, Segment {i}: blende {} reicht ins Messfenster (einschwingen {})", s.blende, s.einschwingen));
        }
        if i > 0 && s.start < ende_davor {
            return Err(format!("{name}, Segment {i}: start {} liegt vor dem Ende {ende_davor} des Segments davor", s.start));
        }
        ende_davor = s.start + s.einschwingen + m;
    }
    Ok(())
}

fn pruefen_quelle(q: &Quelle) -> Result<(), String> {
    match q {
        Quelle::Sinus { zaehler, nenner, phase_grad, blende, abschnitte, .. } => {
            if *nenner < 2 || *zaehler == 0 || 2 * zaehler > *nenner {
                return Err(format!("Sinus: Frequenz fs · {zaehler}/{nenner} liegt nicht zwischen 0 und fs/2"));
            }
            if !phase_grad.is_finite() {
                return Err("Sinus: phase_grad muss endlich sein".into());
            }
            if abschnitte.is_empty() {
                return Err("Sinus: keine Abschnitte".into());
            }
            for (i, a) in abschnitte.iter().enumerate() {
                if a.laenge == 0 || !a.amplitude_l.is_finite() || !a.amplitude_r.is_finite() || a.amplitude_l < 0.0 || a.amplitude_r < 0.0 {
                    return Err(format!("Sinus, Abschnitt {i}: laenge > 0 und Amplituden ≥ 0 verlangt"));
                }
            }
            if *blende > abschnitte[0].laenge || *blende > abschnitte[abschnitte.len() - 1].laenge {
                return Err(format!("Sinus: blende {blende} ist länger als der erste oder letzte Abschnitt"));
            }
        }
        Quelle::Wechsel { halb, amplitude, .. } => {
            if *halb == 0 || !amplitude.is_finite() || *amplitude <= 0.0 {
                return Err("Wechsel: halb ≥ 1 und amplitude > 0 verlangt".into());
            }
        }
        Quelle::Programm { laenge, pegel_db, .. } => {
            if *laenge == 0 || !pegel_db.is_finite() {
                return Err("Programm: laenge ≥ 1 und endlicher Pegel verlangt".into());
            }
        }
        Quelle::RosaRauschen { laenge, pegel_dbfs, .. } => {
            if *laenge == 0 || !pegel_dbfs.is_finite() {
                return Err("RosaRauschen: laenge ≥ 1 und endlicher Pegel verlangt".into());
            }
        }
        Quelle::Datei { laenge, .. } => {
            if *laenge == 0 {
                return Err("Datei: laenge ≥ 1 verlangt".into());
            }
        }
    }
    Ok(())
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
        Plan::Band { periode, amplitude, ausloeser, fenster, abschnitte } => {
            let (p, pa, w) = (*periode, ausloeser.periode, *fenster);
            if p < 2 || pa < 2 {
                return Err(format!("Band: Perioden müssen mindestens 2 Samples sein (Messton {p}, Auslöser {pa})"));
            }
            if !amplitude.is_finite() || *amplitude < 0.0 {
                return Err(format!("Band: amplitude des Messtons muss ≥ 0 sein (ist {amplitude})"));
            }
            let gleich = ausloeser.ziel == AusloeserZiel::Haupt && pa == p;
            if *amplitude == 0.0 && !gleich {
                return Err("Band: ohne Messton (amplitude 0) muss der Auslöser im Hauptsignal liegen und dieselbe Periode haben".into());
            }
            if w == 0 || (2 * w) % p != 0 {
                return Err(format!("Band: fenster {w} ist kein Vielfaches der halben Periode des Messtons ({p}/2)"));
            }
            if ausloeser.ziel == AusloeserZiel::Haupt && pa != p && (w % p != 0 || w % pa != 0) {
                return Err(format!("Band: fenster {w} muss ein Vielfaches beider Perioden sein ({p} und {pa}), damit der Auslöser im Hauptsignal herausfällt"));
            }
            if abschnitte.is_empty() {
                return Err("Band: keine Abschnitte".into());
            }
            let raster = kgv(p, pa);
            let mut ende_davor = abschnitte[0].start;
            for (i, a) in abschnitte.iter().enumerate() {
                if a.start != ende_davor {
                    return Err(format!("Band, Abschnitt {i}: start {} schließt nicht an das Ende {ende_davor} des Abschnitts davor an", a.start));
                }
                if a.laenge < 2 * w || a.laenge % raster != 0 {
                    return Err(format!("Band, Abschnitt {i}: laenge {} muss ein Vielfaches von {raster} Samples sein (beide Perioden) und mindestens zwei Fenster ({}) lang", a.laenge, 2 * w));
                }
                if !a.amplitude.is_finite() || a.amplitude < 0.0 {
                    return Err(format!("Band, Abschnitt {i}: amplitude des Auslösers muss ≥ 0 sein (ist {})", a.amplitude));
                }
                if gleich && *amplitude + a.amplitude <= 0.0 {
                    return Err(format!("Band, Abschnitt {i}: Messton und Auslöser sind beide 0"));
                }
                ende_davor = a.start + a.laenge;
            }
        }
        Plan::Vorecho { hoehe, laenge, .. } => {
            if !hoehe.is_finite() || *hoehe == 0.0 {
                return Err(format!("Vorecho: hoehe muss endlich und ungleich 0 sein (ist {hoehe})"));
            }
            if *laenge == 0 {
                return Err("Vorecho: laenge muss mindestens 1 sein".into());
            }
        }
        Plan::Spitzen { quelle, deckel_dbtp } => {
            pruefen_quelle(quelle)?;
            if deckel_dbtp.is_some_and(|d| !d.is_finite()) {
                return Err("Spitzen: deckel_dbtp muss endlich sein".into());
            }
        }
        Plan::Lautheit { quelle, ziel } => {
            pruefen_quelle(quelle)?;
            if let Some(z) = ziel
                && !(z.lufs.is_finite() && z.toleranz_lu.is_finite() && z.toleranz_lu >= 0.0 && z.deckel_dbtp.is_finite())
            {
                return Err("Lautheit: Ziel braucht endliche Werte und eine Toleranz ≥ 0".into());
            }
        }
        Plan::Aliasprofil { fenster, segmente } => pruefen_toene("Aliasprofil", *fenster, segmente)?,
        Plan::Zweiton { fenster, einschwingen, blende, bin_a, bin_b, amplitude_a, amplitude_b } => {
            let m = *fenster;
            if m < 8 || !m.is_power_of_two() {
                return Err(format!("Zweiton: fenster muss eine Zweierpotenz ≥ 8 sein (ist {m})"));
            }
            if einschwingen % m != 0 || blende > einschwingen {
                return Err(format!("Zweiton: einschwingen {einschwingen} muss ein Vielfaches des Fensters sein und die Blende {blende} fassen"));
            }
            if *bin_a == 0 || *bin_b == 0 || bin_a == bin_b || *bin_a >= m / 2 || *bin_b >= m / 2 {
                return Err(format!("Zweiton: bin_a {bin_a} und bin_b {bin_b} müssen verschieden sein und zwischen 1 und fenster/2 − 1 liegen"));
            }
            if !endlich_positiv(*amplitude_a) || !endlich_positiv(*amplitude_b) {
                return Err("Zweiton: beide Amplituden müssen positiv sein".into());
            }
        }
        Plan::Edc { hoehe, laenge, .. } => {
            if !hoehe.is_finite() || *hoehe == 0.0 {
                return Err(format!("Edc: hoehe muss endlich und ungleich 0 sein (ist {hoehe})"));
            }
            if *laenge == 0 {
                return Err("Edc: laenge muss mindestens 1 sein".into());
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
        // Die Messarten ab Verfahren 8 entstehen in `erzeugen_stereo`; hier bleibt ihr linker Kanal.
        Plan::Band { .. } | Plan::Spitzen { .. } | Plan::Lautheit { .. } => return erzeugen_stereo(plan, abtastrate, latenz).l,
        Plan::Vorecho { vorlauf, hoehe, .. } | Plan::Edc { vorlauf, hoehe, .. } => {
            x[*vorlauf] = *hoehe;
        }
        Plan::Aliasprofil { fenster, segmente } => toene(&mut x, *fenster, segmente),
        Plan::Zweiton { fenster, einschwingen, blende, bin_a, bin_b, amplitude_a, amplitude_b } => {
            let m = *fenster;
            let tabelle = sinus_tabelle(m);
            let (mut ra, mut rb) = (0usize, 0usize);
            for (n, platz) in x.iter_mut().enumerate().take(einschwingen + m) {
                let mut wert = amplitude_a * tabelle[ra] + amplitude_b * tabelle[rb];
                if n < *blende {
                    wert *= glocke(n, *blende);
                }
                *platz = wert;
                ra = (ra + bin_a) % m;
                rb = (rb + bin_b) % m;
            }
        }
    }
    x.into_iter().map(|v| v as f32).collect()
}

fn toene(x: &mut [f64], m: usize, segmente: &[TonSegment]) {
    let tabelle = sinus_tabelle(m);
    for s in segmente {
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

fn als_f32(x: Vec<f64>) -> Vec<f32> {
    x.into_iter().map(|v| v as f32).collect()
}

/// Testsignal beider Kanäle laut Plan, dahinter `latenz` Samples Stille. Bei den Plänen der
/// Verfahren 1 bis 5, 9, 12 und 13 sind beide Kanäle gleich.
///
/// Bricht ab, wenn der Plan ungültig ist oder die Quelle eine Datei ist (deren Samples liefert
/// der Aufrufer, siehe [`crate::messung::Zusatz`]).
pub fn erzeugen_stereo(plan: &Plan, abtastrate: u32, latenz: u32) -> Stereo {
    if let Err(e) = pruefen(plan) {
        panic!("ungültiger Plan: {e}");
    }
    let gesamt = laenge(plan) + latenz as usize;
    match plan {
        Plan::Band { periode, amplitude, ausloeser, abschnitte, .. } => {
            let mess = sinus_tabelle(*periode);
            let ausl = sinus_tabelle(ausloeser.periode);
            let anteile = if ausloeser.ziel == AusloeserZiel::Haupt { ausloeser.kanal.anteile() } else { [0.0, 0.0] };
            let anfang = abschnitte[0].start;
            let (mut l, mut r) = (vec![0.0f64; gesamt], vec![0.0f64; gesamt]);
            for a in abschnitte {
                for n in a.start..a.start + a.laenge {
                    let m = amplitude * mess[(n - anfang) % periode];
                    let t = a.amplitude * ausl[(n - anfang) % ausloeser.periode];
                    l[n] = m + anteile[0] * t;
                    r[n] = m + anteile[1] * t;
                }
            }
            Stereo { l: als_f32(l), r: als_f32(r) }
        }
        Plan::Spitzen { quelle, .. } | Plan::Lautheit { quelle, .. } => {
            let mut s = quelle_erzeugen(quelle, abtastrate);
            s.l.resize(gesamt, 0.0);
            s.r.resize(gesamt, 0.0);
            s
        }
        _ => Stereo::doppelt(erzeugen(plan, abtastrate, latenz)),
    }
}

/// Signal für den Neben-Eingang (externe Sidechain), wenn der Plan eines verlangt: der Auslöser
/// der Band-Messung mit Ziel „sidechain“. Gleich lang wie das Testsignal.
pub fn sidechain(plan: &Plan, latenz: u32) -> Option<Stereo> {
    let Plan::Band { ausloeser, abschnitte, .. } = plan else { return None };
    if ausloeser.ziel != AusloeserZiel::Sidechain || pruefen(plan).is_err() {
        return None;
    }
    let gesamt = laenge(plan) + latenz as usize;
    let ausl = sinus_tabelle(ausloeser.periode);
    let anteile = ausloeser.kanal.anteile();
    let anfang = abschnitte[0].start;
    let (mut l, mut r) = (vec![0.0f64; gesamt], vec![0.0f64; gesamt]);
    for a in abschnitte {
        for n in a.start..a.start + a.laenge {
            let t = a.amplitude * ausl[(n - anfang) % ausloeser.periode];
            l[n] = anteile[0] * t;
            r[n] = anteile[1] * t;
        }
    }
    Some(Stereo { l: als_f32(l), r: als_f32(r) })
}

/// Signal einer Quelle (ohne angehängte Stille). Für `Quelle::Datei` bricht es ab.
pub fn quelle_erzeugen(quelle: &Quelle, abtastrate: u32) -> Stereo {
    match quelle {
        Quelle::Sinus { vorlauf, zaehler, nenner, phase_grad, blende, abschnitte, nachlauf } => {
            let phase = phase_grad.to_radians();
            let tabelle: Vec<f64> = (0..*nenner).map(|r| (2.0 * PI * r as f64 / *nenner as f64 + phase).sin()).collect();
            let ton: usize = abschnitte.iter().map(|a| a.laenge).sum();
            let n_gesamt = vorlauf + ton + nachlauf;
            let (mut l, mut r) = (vec![0.0f64; n_gesamt], vec![0.0f64; n_gesamt]);
            let mut i = 0usize; // Sample ab Beginn des Tons
            let mut rest = 0usize;
            for a in abschnitte {
                for _ in 0..a.laenge {
                    let mut wert = tabelle[rest];
                    if i < *blende {
                        wert *= glocke(i, *blende);
                    }
                    let bis_ende = ton - 1 - i;
                    if bis_ende < *blende {
                        wert *= glocke(bis_ende, *blende);
                    }
                    l[vorlauf + i] = a.amplitude_l * wert;
                    r[vorlauf + i] = a.amplitude_r * wert;
                    i += 1;
                    rest = (rest + zaehler) % nenner;
                }
            }
            Stereo { l: als_f32(l), r: als_f32(r) }
        }
        Quelle::Wechsel { vorlauf, halb, amplitude, nachlauf } => {
            let mut x = vec![0.0f32; vorlauf + 2 * halb + nachlauf];
            for i in 0..2 * halb {
                // zweite Hälfte mit umgekehrter Phase: die Samples halb − 1 und halb sind gleich
                let gerade = if i < *halb { i % 2 == 0 } else { i % 2 == 1 };
                x[vorlauf + i] = if gerade { *amplitude as f32 } else { -(*amplitude as f32) };
            }
            Stereo::doppelt(x)
        }
        Quelle::Programm { laenge, pegel_db, saat } => crate::programm::erzeugen(abtastrate, *laenge, *pegel_db, *saat),
        Quelle::RosaRauschen { laenge, pegel_dbfs, saat } => rosa_rauschen_stereo(abtastrate, *laenge, *pegel_dbfs, *saat),
        Quelle::Datei { name, .. } => panic!("Quelle „{name}“ ist eine Datei: ihre Samples kommen aus der Datei, nicht aus dem Plan"),
    }
}

/// WAV-Datei als Testsignal lesen: Mono (auf beide Kanäle) oder Stereo, 16/24/32 Bit ganzzahlig
/// oder 32 Bit Gleitkomma. Liefert Signal, Abtastrate und SHA-256 der Datei.
pub fn wav_lesen(pfad: &std::path::Path) -> Result<(Stereo, u32, String), String> {
    use sha2::Digest;
    const MAX_AUDIO_SAMPLE_RATE: u32 = 768_000;
    const MAX_AUDIO_FRAMES: usize = 120_000_000;
    let fehler = |e: &dyn std::fmt::Display| format!("{}: {e}", pfad.display());
    let bytes = std::fs::read(pfad).map_err(|e| fehler(&e))?;
    let sha: String = sha2::Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    let mut leser = hound::WavReader::new(std::io::Cursor::new(bytes)).map_err(|e| fehler(&e))?;
    let spec = leser.spec();
    if spec.sample_rate == 0 || spec.sample_rate > MAX_AUDIO_SAMPLE_RATE {
        return Err(fehler(&format!("Abtastrate {} Hz außerhalb des gültigen Bereichs", spec.sample_rate)));
    }
    if spec.channels == 0 || spec.channels > 2 {
        return Err(fehler(&format!("{} Kanäle; erlaubt sind Mono und Stereo", spec.channels)));
    }
    let max_samples = MAX_AUDIO_FRAMES.saturating_mul(spec.channels as usize);
    let mut werte = Vec::new();
    match spec.sample_format {
        hound::SampleFormat::Float => {
            if spec.bits_per_sample != 32 {
                return Err(fehler(&format!("ungültige Gleitkomma-Bittiefe {} Bit", spec.bits_per_sample)));
            }
            for s in leser.samples::<f32>() {
                if werte.len() >= max_samples {
                    return Err(fehler(&format!("Datei überschreitet das Limit von {MAX_AUDIO_FRAMES} Frames")));
                }
                let v = s.map_err(|e| fehler(&e))?;
                if !v.is_finite() {
                    return Err(fehler(&format!("Sample {} ist NaN oder unendlich", werte.len())));
                }
                werte.push(v);
            }
        }
        hound::SampleFormat::Int => {
            if spec.bits_per_sample == 0 || spec.bits_per_sample > 32 {
                return Err(fehler(&format!("ungültige Bittiefe {} Bit", spec.bits_per_sample)));
            }
            let teiler = (1u64 << (spec.bits_per_sample - 1)) as f64;
            for s in leser.samples::<i32>() {
                if werte.len() >= max_samples {
                    return Err(fehler(&format!("Datei überschreitet das Limit von {MAX_AUDIO_FRAMES} Frames")));
                }
                let v = (s.map_err(|e| fehler(&e))? as f64 / teiler) as f32;
                if !v.is_finite() {
                    return Err(fehler(&format!("Sample {} ist NaN oder unendlich", werte.len())));
                }
                werte.push(v);
            }
        }
    }
    let signal = if spec.channels == 1 { Stereo::doppelt(werte) } else { Stereo { l: werte.iter().step_by(2).copied().collect(), r: werte.iter().skip(1).step_by(2).copied().collect() } };
    if signal.is_empty() {
        return Err(fehler(&"die Datei enthält keine Samples"));
    }
    Ok((signal, spec.sample_rate, sha))
}

/// Deterministisches Rosa Rauschen (−3,01 dB/Oktave) über eine abtastraten-unabhängige Kaskade
/// aus 7 Pol-Nullstellen-Stufen 1. Ordnung (bilinear transformiert von 10 Hz bis 0,45·fs),
/// gleichstromfrei und exakt auf `rms_dbfs` kalibriert.
pub fn rosa_rauschen(abtastrate: u32, laenge: usize, rms_dbfs: f64, saat: u64) -> Vec<f32> {
    if laenge == 0 {
        return Vec::new();
    }
    let fs = abtastrate.max(1000) as f64;
    let f_lo = 10.0f64;
    let f_hi = (0.45 * fs).max(f_lo * 4.0);
    const STUFEN: usize = 7;
    let schritt = (f_hi / f_lo).powf(1.0 / (2 * STUFEN) as f64);

    struct Stufe {
        b0: f64,
        b1: f64,
        a1: f64,
        x1: f64,
        y1: f64,
    }
    let mut kaskade: Vec<Stufe> = (0..STUFEN)
        .map(|i| {
            let fp = f_lo * schritt.powi((2 * i) as i32);
            let fz = f_lo * schritt.powi((2 * i + 1) as i32);
            let a = (PI * fp / fs).tan();
            let b = (PI * fz / fs).tan();
            let nenner = 1.0 + a;
            Stufe { b0: (1.0 + b) / nenner, b1: (b - 1.0) / nenner, a1: (a - 1.0) / nenner, x1: 0.0, y1: 0.0 }
        })
        .collect();

    let mut rng = crate::programm::Zufall(saat ^ 0x5049_4E4B_0000_0001);
    let aufwaerm = (abtastrate as usize / 8).max(512);
    let mut step = |x: f64| -> f64 {
        let mut v = x;
        for s in &mut kaskade {
            let y = s.b0 * v + s.b1 * s.x1 - s.a1 * s.y1;
            s.x1 = v;
            s.y1 = y;
            v = y;
        }
        v
    };
    for _ in 0..aufwaerm {
        let _ = step(rng.gleich());
    }

    let mut werte = Vec::with_capacity(laenge);
    let mut summe = 0.0f64;
    for _ in 0..laenge {
        let v = step(rng.gleich());
        werte.push(v);
        summe += v;
    }
    // Mittelwert entfernen (DC-frei) und exakt auf Ziel-RMS kalibrieren
    let mittel = summe / laenge as f64;
    let mut energie = 0.0f64;
    for v in &mut werte {
        *v -= mittel;
        energie += *v * *v;
    }
    let rms_ist = (energie / laenge as f64).sqrt();
    let ziel_rms = 10f64.powf(rms_dbfs / 20.0);
    let faktor = if rms_ist > 0.0 { ziel_rms / rms_ist } else { 0.0 };
    werte.into_iter().map(|v| (v * faktor) as f32).collect()
}

/// Deterministisches Stereo-Rosa-Rauschen (unkorrelierter linker und rechter Kanal).
pub fn rosa_rauschen_stereo(abtastrate: u32, laenge: usize, rms_dbfs: f64, saat: u64) -> Stereo {
    Stereo {
        l: rosa_rauschen(abtastrate, laenge, rms_dbfs, saat),
        r: rosa_rauschen(abtastrate, laenge, rms_dbfs, saat ^ 0x9E37_79B9_7F4A_7C15),
    }
}

/// Kurzweg zum Farina-Log-Sine-Sweep (`analyse::farina::sweep_erzeugen`).
pub fn farina_sweep(abtastrate: u32, plan: &crate::analyse::farina::FarinaPlan, latenz: u32) -> Vec<f32> {
    crate::analyse::farina::sweep_erzeugen(abtastrate, plan, latenz)
}

/// Kurzweg zum kalibrierten Farina-Inversfilter (`analyse::farina::invers_erzeugen`).
pub fn farina_invers(abtastrate: u32, plan: &crate::analyse::farina::FarinaPlan) -> Vec<f64> {
    crate::analyse::farina::invers_erzeugen(abtastrate, plan)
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

    #[test]
    fn wav_44_bytes_bits_128_kein_shift_panic() {
        let mut d = Vec::with_capacity(44);
        d.extend_from_slice(b"RIFF");
        d.extend_from_slice(&36u32.to_le_bytes());
        d.extend_from_slice(b"WAVEfmt ");
        d.extend_from_slice(&16u32.to_le_bytes());
        d.extend_from_slice(&1u16.to_le_bytes()); // PCM
        d.extend_from_slice(&1u16.to_le_bytes()); // Mono
        d.extend_from_slice(&48_000u32.to_le_bytes());
        d.extend_from_slice(&(48_000u32 * 16).to_le_bytes());
        d.extend_from_slice(&16u16.to_le_bytes());
        d.extend_from_slice(&128u16.to_le_bytes()); // bits_per_sample = 128
        d.extend_from_slice(b"data");
        d.extend_from_slice(&0u32.to_le_bytes());
        assert_eq!(d.len(), 44);
        let p = std::env::temp_dir().join(format!("osynth-mp-bps128-{}.wav", std::process::id()));
        std::fs::write(&p, &d).unwrap();
        let erg = wav_lesen(&p);
        let _ = std::fs::remove_file(&p);
        assert!(erg.is_err(), "WAV mit 128 Bit muss sauber mit Err abgelehnt werden");
    }

    #[test]
    fn wav_44_bytes_rate_u32_max_abgelehnt() {
        let mut d = Vec::with_capacity(44);
        d.extend_from_slice(b"RIFF");
        d.extend_from_slice(&36u32.to_le_bytes());
        d.extend_from_slice(b"WAVEfmt ");
        d.extend_from_slice(&16u32.to_le_bytes());
        d.extend_from_slice(&1u16.to_le_bytes()); // PCM
        d.extend_from_slice(&1u16.to_le_bytes()); // Mono
        d.extend_from_slice(&u32::MAX.to_le_bytes());
        d.extend_from_slice(&u32::MAX.to_le_bytes()); // block_align=1 -> byte_rate=u32::MAX
        d.extend_from_slice(&1u16.to_le_bytes());
        d.extend_from_slice(&8u16.to_le_bytes());
        d.extend_from_slice(b"data");
        d.extend_from_slice(&0u32.to_le_bytes());
        let p = std::env::temp_dir().join(format!("osynth-mp-rate-{}.wav", std::process::id()));
        std::fs::write(&p, &d).unwrap();
        let erg = wav_lesen(&p);
        let _ = std::fs::remove_file(&p);
        assert!(erg.is_err(), "WAV mit rate=u32::MAX muss sauber abgelehnt werden");
    }
}
