//! Messen: Kandidat und Plan ergeben eine Rohaufnahme. Dazu Standardpläne und die CPU-Messung.
//! Paket Analyse.
use crate::aufnahme::{Abschnitt, Aufnahme, Fall, Kanaele, PegelSegment, Plan, SCHEMA, Stereo, TonSegment};
use crate::ergebnis::Leistung;
use crate::kandidat::Kandidat;
use crate::referenz::Referenz;
use crate::runden;
use std::f64::consts::PI;

/// Fenster der Obertonmessung, wenn nichts anderes verlangt ist.
pub const TON_FENSTER: usize = 65536;
/// Höhe des Impulses und Amplitude des Sweeps in den Standardplänen (−12 dBFS).
pub const STANDARD_AMPLITUDE: f64 = 0.25;

/// Kandidat frisch starten, Testsignal laut Plan durchrechnen, Rohaufnahme zurückgeben.
/// `name` wird der Ordnername des Falls, `soll` beschreibt bei Prüfgeräten das Gerät.
///
/// Fehler: ungültiger Plan oder Name, Fehler des Kandidaten, Antwort mit anderer Länge als das
/// Testsignal, oder eine gemeldete Latenz, die sich während der Aufnahme ändert.
pub fn aufnehmen(kandidat: &mut dyn Kandidat, name: &str, plan: Plan, soll: Option<Referenz>) -> Result<Aufnahme, String> {
    aufnehmen_mit(kandidat, name, plan, soll, &Zusatz::default())
}

/// Was eine Aufnahme über Plan und Kandidat hinaus bestimmt. Die Vorgabe ist das Verhalten von
/// [`aufnehmen`]: beide Kanäle gleich, ausgewertet wird links.
#[derive(Clone, Debug, Default)]
pub struct Zusatz {
    /// Kanal-Weg des Testsignals und Paar der Ausgänge (Verfahren, Abschnitt „Kanäle“)
    pub kanaele: Option<Kanaele>,
    /// Samples des Testsignals, wenn die Quelle des Plans eine Datei ist
    pub stimulus: Option<Stereo>,
    /// Frequenzgang: Abweichung von 0 dB und von der reinen Verzögerung melden
    pub neutral: bool,
}

/// Wie [`aufnehmen`], mit Kanal-Weg und (für Dateien) fertigem Testsignal. Verlangt der Plan ein
/// Signal am Neben-Eingang (Band-Messung mit Auslöser an der Sidechain), bekommt der Kandidat es
/// über [`Kandidat::rechnen_mit`]; hat er keinen Neben-Eingang, ist das ein Fehler.
pub fn aufnehmen_mit(kandidat: &mut dyn Kandidat, name: &str, plan: Plan, soll: Option<Referenz>, zusatz: &Zusatz) -> Result<Aufnahme, String> {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_+-.".contains(c)) {
        return Err(format!("Name des Falls „{name}“: erlaubt sind nur a–z, 0–9 und _ + - ."));
    }
    crate::signal::pruefen(&plan)?;
    let abtastrate = kandidat.abtastrate();
    if abtastrate == 0 {
        return Err("Kandidat meldet Abtastrate 0".into());
    }
    kandidat.neu_starten()?;
    let latenz = kandidat.latenz();
    let ist_datei = matches!(&plan, Plan::Spitzen { quelle: crate::aufnahme::Quelle::Datei { .. }, .. } | Plan::Lautheit { quelle: crate::aufnahme::Quelle::Datei { .. }, .. });
    let mut stimulus = match (&zusatz.stimulus, ist_datei) {
        (Some(s), true) => {
            let soll_laenge = crate::signal::laenge(&plan);
            if s.l.len() != soll_laenge || s.r.len() != soll_laenge {
                return Err(format!("Testsignal aus der Datei hat {} Samples, der Plan nennt {soll_laenge}", s.l.len()));
            }
            let mut s = s.clone();
            s.l.resize(soll_laenge + latenz as usize, 0.0);
            s.r.resize(soll_laenge + latenz as usize, 0.0);
            s
        }
        (None, true) => return Err("Die Quelle des Plans ist eine Datei, aber ihre Samples fehlen".into()),
        (Some(_), false) => return Err("Ein fertiges Testsignal gibt es nur für Pläne mit einer Datei als Quelle".into()),
        (None, false) => crate::signal::erzeugen_stereo(&plan, abtastrate, latenz),
    };
    if let Some(k) = zusatz.kanaele {
        let [fl, fr] = k.ein.faktoren();
        // Faktoren 0, 1 und −1: exakt in 32 Bit
        stimulus.l.iter_mut().for_each(|v| *v *= fl);
        stimulus.r.iter_mut().for_each(|v| *v *= fr);
    }
    let sidechain = crate::signal::sidechain(&plan, latenz);
    if sidechain.is_some() && !kandidat.hat_sidechain() {
        return Err(format!("{}: Der Plan legt den Auslöser an den Neben-Eingang (Sidechain), der Kandidat hat keinen", kandidat.info().name));
    }
    let antwort = kandidat.rechnen_mit(&stimulus, sidechain.as_ref())?;
    if antwort.l.len() != stimulus.len() || antwort.r.len() != stimulus.len() {
        return Err(format!("Antwort hat {} / {} Samples (links / rechts), das Testsignal {}", antwort.l.len(), antwort.r.len(), stimulus.len()));
    }
    let latenz_danach = kandidat.latenz();
    if latenz_danach != latenz {
        return Err(format!("gemeldete Latenz hat sich während der Aufnahme geändert: {latenz} → {latenz_danach} Samples"));
    }
    let fall = Fall {
        schema: SCHEMA,
        name: name.into(),
        abtastrate,
        blockgroesse: kandidat.blockgroesse() as u32,
        latenz_gemeldet: latenz,
        kandidat: kandidat.info(),
        plan,
        soll,
        kanaele: zusatz.kanaele,
        ausgang: None,
        neutral: zusatz.neutral,
        teile: Vec::new(),
    };
    Ok(Aufnahme { fall, stimulus, antwort })
}

/// Summe mehrerer Messungen desselben Kandidaten (Verfahren 14): Die Antworten der Teile werden
/// Sample für Sample in 64 Bit addiert und auf 32 Bit gerundet. Das Ergebnis ist eine Aufnahme
/// wie jede andere (Impuls oder Sweep) und wird genauso ausgewertet.
///
/// Alle Teile brauchen denselben Plan, dieselbe Abtastrate und denselben Kanal-Weg. Melden sie
/// verschiedene Latenzen, gilt die größte; kürzere Aufnahmen werden mit Stille aufgefüllt.
pub fn summieren(name: &str, teile: &[&Aufnahme]) -> Result<Aufnahme, String> {
    let erste = teile.first().ok_or("Summe: keine Teile")?;
    if !matches!(erste.fall.plan, Plan::Impuls { .. } | Plan::Sweep { .. }) {
        return Err(format!("Summe: nur für Frequenzgänge (Impuls oder Sweep), nicht für „{}“", erste.fall.plan.art()));
    }
    for t in teile {
        if t.fall.plan != erste.fall.plan || t.fall.abtastrate != erste.fall.abtastrate || t.fall.kanaele != erste.fall.kanaele {
            return Err(format!("Summe: „{}“ und „{}“ sind mit verschiedenem Testsignal, verschiedener Abtastrate oder verschiedenem Kanal-Weg gemessen", erste.fall.name, t.fall.name));
        }
    }
    let latenz = teile.iter().map(|t| t.fall.latenz_gemeldet).max().unwrap_or(0);
    let laenge = crate::signal::laenge(&erste.fall.plan) + latenz as usize;
    let addieren = |kanal: fn(&Stereo) -> &Vec<f32>| -> Vec<f32> { (0..laenge).map(|n| teile.iter().map(|t| kanal(&t.antwort).get(n).copied().unwrap_or(0.0) as f64).sum::<f64>() as f32).collect() };
    let mut stimulus = teile.iter().max_by_key(|t| t.fall.latenz_gemeldet).map(|t| t.stimulus.clone()).unwrap_or_default();
    stimulus.l.resize(laenge, 0.0);
    stimulus.r.resize(laenge, 0.0);
    let mut fall = erste.fall.clone();
    fall.name = name.into();
    fall.latenz_gemeldet = latenz;
    fall.kandidat.name = format!("Summe von {} Messungen: {}", teile.len(), erste.fall.kandidat.name);
    fall.kandidat.spec = "summe".into();
    fall.kandidat.parameter = Vec::new();
    fall.kandidat.zustand_sha256 = None;
    fall.soll = None;
    fall.neutral = true;
    fall.teile = teile.iter().map(|t| t.fall.name.clone()).collect();
    Ok(Aufnahme { fall, stimulus, antwort: Stereo { l: addieren(|s| &s.l), r: addieren(|s| &s.r) } })
}

/// Erste Blöcke, die bei der CPU-Messung nicht zählen.
const LEISTUNG_VORLAUF_BLOECKE: usize = 10;

/// CPU-Last nach Verfahren 6: 10 s Sinus 997 Hz bei −12 dBFS, Rechenzeit je Block.
///
/// Der Median ist bei gerader Anzahl das Mittel der beiden mittleren Werte. Der 99-%-Wert ist
/// der kleinste Wert, unter oder auf dem mindestens 99 % der Blöcke liegen. Ein letzter,
/// kürzerer Block zählt nicht.
pub fn leistung(kandidat: &mut dyn Kandidat) -> Result<Leistung, String> {
    let abtastrate = kandidat.abtastrate();
    let blockgroesse = kandidat.blockgroesse();
    if abtastrate == 0 || blockgroesse == 0 {
        return Err("Kandidat meldet Abtastrate oder Blockgröße 0".into());
    }
    kandidat.neu_starten()?;
    let fs = abtastrate as usize;
    let amplitude = 10f64.powf(-12.0 / 20.0);
    // W9b: Kurzer Aufwärmlauf (0,25 s) vor der Zeit- und CPU-Messung (Caches, CPU-Takt, Plugin-Init),
    // ohne die Blockanzahl der eigentlichen 10-s-Messung zu verändern.
    let aufwaerm_n = (fs / 4).max(blockgroesse).min(fs);
    let aufwaerm: Vec<f32> = (0..aufwaerm_n)
        .map(|n| (amplitude * (2.0 * PI * ((997 * n) % fs) as f64 / fs as f64).sin()) as f32)
        .collect();
    kandidat.rechnen(&Stereo::doppelt(aufwaerm))?;

    let signal: Vec<f32> = (0..10 * fs).map(|n| (amplitude * (2.0 * PI * ((997 * n) % fs) as f64 / fs as f64).sin()) as f32).collect();
    let stimulus = Stereo::doppelt(signal);

    let cpu_davor = kandidat.cpu_sekunden();
    kandidat.rechnen(&stimulus)?;
    let cpu_danach = kandidat.cpu_sekunden();

    let volle_bloecke = stimulus.len() / blockgroesse;
    let zeiten = kandidat.blockzeiten_ns();
    let bis = zeiten.len().min(volle_bloecke);
    if bis <= LEISTUNG_VORLAUF_BLOECKE {
        return Err(format!("CPU-Messung: nur {} Blockzeiten, gebraucht werden mehr als {LEISTUNG_VORLAUF_BLOECKE}", zeiten.len()));
    }
    let mut werte: Vec<f64> = zeiten[LEISTUNG_VORLAUF_BLOECKE..bis].iter().map(|z| *z as f64).collect();
    werte.sort_by(f64::total_cmp);
    let n = werte.len();
    let median_ns = if n % 2 == 1 { werte[n / 2] } else { (werte[n / 2 - 1] + werte[n / 2]) / 2.0 };
    let mittel_ns = werte.iter().sum::<f64>() / n as f64;
    let p99_ns = werte[(99 * n).div_ceil(100) - 1];
    let max_ns = werte[n - 1];
    let block_dauer_ns = blockgroesse as f64 / abtastrate as f64 * 1e9;
    let last = |ns: f64| ns / block_dauer_ns * 100.0;
    Ok(Leistung {
        abtastrate,
        blockgroesse: blockgroesse as u32,
        bloecke: n,
        block_dauer_ns,
        median_ns,
        mittel_ns,
        p99_ns,
        max_ns,
        last_median_prozent: last(median_ns),
        last_p99_prozent: last(p99_ns),
        last_max_prozent: last(max_ns),
        cpu_sekunden: match (cpu_davor, cpu_danach) {
            (Some(davor), Some(danach)) => Some(danach - davor),
            _ => None,
        },
    })
}

/// `wert` auf das nächste Vielfache von `raster` aufrunden.
fn aufrunden(wert: usize, raster: usize) -> usize {
    wert.div_ceil(raster) * raster
}

/// Sekunden in Samples (gerundet), aufgerundet auf ein Vielfaches von `raster`, mindestens `raster`.
fn samples(sekunden: f64, abtastrate: u32, raster: usize) -> usize {
    aufrunden((runden(sekunden * abtastrate as f64).max(0.0) as usize).max(1), raster)
}

/// Amplitude zu einem Pegel in dBFS.
pub fn amplitude(pegel_dbfs: f64) -> f64 {
    10f64.powf(pegel_dbfs / 20.0)
}

/// Periode in Samples für Kennlinie und Sprung: das durch 4 teilbare P, dessen Frequenz fs / P
/// der gewünschten am nächsten liegt.
pub fn periode_fuer(abtastrate: u32, frequenz_hz: f64) -> usize {
    (4.0 * runden(abtastrate as f64 / frequenz_hz / 4.0)).max(4.0) as usize
}

/// Standardplan Impuls: Vorlauf fs/10, Höhe 0,25, Länge 4 s.
pub fn plan_impuls(abtastrate: u32) -> Plan {
    plan_impuls_laenge(abtastrate, 4 * abtastrate as usize)
}

/// Impuls mit freier Länge des Messfensters (in Samples).
pub fn plan_impuls_laenge(abtastrate: u32, laenge: usize) -> Plan {
    Plan::Impuls { vorlauf: abtastrate as usize / 10, hoehe: STANDARD_AMPLITUDE, laenge }
}

/// Standardplan Sweep: 10 Hz bis 0,49 · fs über 4 s, Amplitude 0,25, Blende fs/100, davor fs/10
/// und danach 2 s Stille.
pub fn plan_sweep(abtastrate: u32) -> Plan {
    plan_sweep_dauer(abtastrate, 4 * abtastrate as usize, 2 * abtastrate as usize)
}

/// Sweep mit freier Dauer und freiem Nachlauf (in Samples).
pub fn plan_sweep_dauer(abtastrate: u32, dauer: usize, nachlauf: usize) -> Plan {
    let fs = abtastrate as usize;
    Plan::Sweep { vorlauf: fs / 10, dauer, f_start: 10.0, f_ende: 0.49 * abtastrate as f64, amplitude: STANDARD_AMPLITUDE, blende: (fs / 100).min(dauer / 2), nachlauf }
}

/// Standardplan Obertöne: je Frequenz und Pegel ein Ton (Frequenzen außen, Pegel innen),
/// Fenster 65536, Einschwingen ein Fenster.
pub fn plan_ton(abtastrate: u32, frequenzen_hz: &[f64], pegel_dbfs: &[f64]) -> Plan {
    plan_ton_frei(abtastrate, frequenzen_hz, pegel_dbfs, TON_FENSTER, TON_FENSTER as f64 / abtastrate as f64)
}

/// Obertöne mit freiem Fenster (Zweierpotenz) und freier Einschwingzeit. Der Punkt jedes Tons
/// ist die ungerade Zahl, die f · M / fs am nächsten liegt. Die Einschwingzeit wird auf ganze
/// Fenster aufgerundet (0 bleibt 0), die Blende ist fs/100, zwischen den Tönen liegt ein halbes
/// Fenster Stille.
pub fn plan_ton_frei(abtastrate: u32, frequenzen_hz: &[f64], pegel_dbfs: &[f64], fenster: usize, einschwingen_s: f64) -> Plan {
    let einschwingen = if einschwingen_s > 0.0 { samples(einschwingen_s, abtastrate, fenster) } else { 0 };
    let blende = (abtastrate as usize / 100).min(einschwingen);
    // fenster/2 ist gerade, der größte ungerade Punkt darunter also fenster/2 − 1
    let groesster_punkt = (fenster / 2).saturating_sub(1).max(1);
    let mut segmente = Vec::new();
    let mut start = 0usize;
    for f in frequenzen_hz {
        let genau = f * fenster as f64 / abtastrate as f64;
        let bin = ((2.0 * runden((genau - 1.0) / 2.0) + 1.0).max(1.0) as usize).min(groesster_punkt);
        for pegel in pegel_dbfs {
            segmente.push(TonSegment { start, einschwingen, bin, amplitude: amplitude(*pegel), blende });
            start += einschwingen + fenster + fenster / 2;
        }
    }
    Plan::Ton { fenster, segmente }
}

/// Kennlinie: Pegel von `von_dbfs` bis `bis_dbfs` in Schritten von `schritt_db`, aufsteigend,
/// je Pegel `einschwingen_s` warten und `fenster_s` messen (beides auf Vielfache von 2 · periode
/// aufgerundet). Die Frequenz ist fs / periode, siehe [`periode_fuer`].
pub fn plan_kennlinie(abtastrate: u32, periode: usize, von_dbfs: f64, bis_dbfs: f64, schritt_db: f64, einschwingen_s: f64, fenster_s: f64) -> Plan {
    let raster = 2 * periode.max(1);
    let einschwingen = if einschwingen_s > 0.0 { samples(einschwingen_s, abtastrate, raster) } else { 0 };
    let fenster = samples(fenster_s, abtastrate, raster);
    let anzahl = if schritt_db > 0.0 && bis_dbfs >= von_dbfs { ((bis_dbfs - von_dbfs) / schritt_db + 1e-9).floor() as usize + 1 } else { 0 };
    let segmente = (0..anzahl)
        .map(|i| PegelSegment { start: i * (einschwingen + fenster), einschwingen, fenster, amplitude: amplitude(von_dbfs + i as f64 * schritt_db) })
        .collect();
    Plan::Kennlinie { periode, segmente }
}

/// Sprünge: Abschnitte mit den Pegeln `pegel_dbfs` und den Dauern `dauer_s` (gleich viele),
/// jede Dauer auf ganze Perioden aufgerundet, mindestens zwei.
pub fn plan_sprung(abtastrate: u32, periode: usize, pegel_dbfs: &[f64], dauer_s: &[f64]) -> Plan {
    assert_eq!(pegel_dbfs.len(), dauer_s.len(), "plan_sprung: je Pegel eine Dauer");
    let raster = periode.max(1);
    let mut abschnitte = Vec::new();
    let mut start = 0usize;
    for (pegel, dauer) in pegel_dbfs.iter().zip(dauer_s) {
        let laenge = samples(*dauer, abtastrate, raster).max(2 * raster);
        abschnitte.push(Abschnitt { start, laenge, amplitude: amplitude(*pegel) });
        start += laenge;
    }
    Plan::Sprung { periode, abschnitte }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signal::pruefen;

    #[test]
    fn standardplaene_halten_das_verfahren_ein() {
        for fs in [44100u32, 48000, 96000] {
            let f = fs as usize;
            assert_eq!(plan_impuls(fs), Plan::Impuls { vorlauf: f / 10, hoehe: 0.25, laenge: 4 * f });
            assert_eq!(plan_impuls_laenge(fs, 1000), Plan::Impuls { vorlauf: f / 10, hoehe: 0.25, laenge: 1000 });
            assert_eq!(plan_sweep(fs), Plan::Sweep { vorlauf: f / 10, dauer: 4 * f, f_start: 10.0, f_ende: 0.49 * fs as f64, amplitude: 0.25, blende: f / 100, nachlauf: 2 * f });
            let periode = periode_fuer(fs, 1000.0);
            assert_eq!(periode % 4, 0);
            for plan in [
                plan_impuls(fs),
                plan_sweep(fs),
                plan_ton(fs, &[100.0, 997.0, 5000.0, 10000.0], &[-20.0, -6.0, 0.0]),
                plan_ton_frei(fs, &[1.0, 1000.0, 30000.0], &[-6.0], 4096, 0.0),
                plan_kennlinie(fs, periode, -60.0, 0.0, 0.5, 0.1, 0.05),
                plan_sprung(fs, periode, &[-30.0, -6.0, -30.0], &[0.2, 0.5, 0.5]),
            ] {
                pruefen(&plan).unwrap_or_else(|e| panic!("{fs}: {e}"));
            }
        }
    }

    #[test]
    fn ton_nimmt_den_naechsten_ungeraden_punkt() {
        let Plan::Ton { fenster, segmente } = plan_ton(48000, &[1000.0, 997.0], &[-6.0, 0.0]) else { panic!() };
        assert_eq!(fenster, 65536);
        assert_eq!(segmente.len(), 4);
        // 1000 Hz · 65536 / 48000 = 1365,33 → 1365; 997 Hz → 1361,24 → 1361
        assert_eq!(segmente[0].bin, 1365);
        assert_eq!(segmente[2].bin, 1361);
        assert_eq!(segmente[0].einschwingen, 65536);
        assert_eq!(segmente[0].blende, 480);
        assert_eq!(segmente[1].start, 65536 * 2 + 32768);
        assert!((segmente[0].amplitude - 0.5011872336272722).abs() < 1e-15);
        assert_eq!(segmente[1].amplitude, 1.0);
        // gerade Zahl genau getroffen: aufrunden auf die nächste ungerade ist erlaubt, Hauptsache ungerade und Nachbar
        let Plan::Ton { segmente, .. } = plan_ton_frei(48000, &[48000.0 * 20.0 / 1024.0], &[0.0], 1024, 0.0) else { panic!() };
        assert!(segmente[0].bin == 19 || segmente[0].bin == 21);
        assert_eq!(segmente[0].blende, 0);
    }

    #[test]
    fn kennlinie_und_sprung_runden_auf_perioden() {
        let Plan::Kennlinie { periode, segmente } = plan_kennlinie(48000, 48, -60.0, 0.0, 0.5, 0.1, 0.05) else { panic!() };
        assert_eq!(periode, 48);
        assert_eq!(segmente.len(), 121);
        assert_eq!(segmente[0].einschwingen, 4800);
        assert_eq!(segmente[0].fenster, 2400);
        assert_eq!(segmente[1].start, 7200);
        assert_eq!(segmente[120].amplitude, 1.0);
        let Plan::Kennlinie { segmente, .. } = plan_kennlinie(44100, 44, -20.0, -10.0, 5.0, 0.1, 0.05) else { panic!() };
        assert_eq!(segmente.len(), 3);
        assert_eq!(segmente[0].einschwingen, 4488);
        assert_eq!(segmente[0].fenster, 2288);
        let Plan::Sprung { abschnitte, .. } = plan_sprung(44100, 44, &[-30.0, -6.0], &[0.1, 0.25]) else { panic!() };
        assert_eq!(abschnitte[0].laenge, 4444);
        assert_eq!(abschnitte[1].start, 4444);
        assert_eq!(abschnitte[1].laenge, 11044);
    }
}
