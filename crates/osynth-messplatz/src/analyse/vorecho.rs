//! Verfahren 9: Vor- und Nachschwingen der Impulsantwort um ihre Hauptspitze, breitbandig und
//! je Oktavband.
use super::{Komplex, fft_reell, rechts_abweichung};
use crate::aufnahme::Aufnahme;
use crate::ergebnis::{BandSchwingen, Huellkurve, Schwingen, Vorecho};
use crate::{DB_BODEN, db, db_leistung};
use rustfft::FftPlanner;

/// Schwellen relativ zur Spitze, zu denen Dauern gemeldet werden.
pub const SCHWELLEN_DB: [f64; 3] = [-60.0, -80.0, -100.0];
/// Mittenfrequenzen der Oktavbänder; benutzt werden die mit fc · 2^1,5 < fs/2 (dort ist das
/// Bandfilter auf −88 dB gefallen und wird von der halben Abtastrate nicht abgeschnitten).
pub const BAND_MITTEN_HZ: [f64; 10] = [31.5, 63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
/// Breite des Bandfilters: Standardabweichung der Gauß-Glocke über log2(f), in Oktaven.
pub const BAND_SIGMA_OKTAVEN: f64 = 1.0 / 3.0;
/// Ein Band wird nur ausgewertet, wenn die Spitze seiner Hüllkurve mindestens diesen Anteil der
/// Hauptspitze erreicht (−120 dB). Darunter steht dort nur Rundung, und die Lage der Spitze
/// wäre Zufall.
pub const BAND_AB: f64 = 1e-6;
/// Höchstens so viele Punkte hat die Hüllkurve in `daten.json`.
const KURVEN_PUNKTE: usize = 2048;

fn anteil_db(teil: f64, gesamt: f64) -> f64 {
    if gesamt > 0.0 { db_leistung(teil / gesamt) } else { DB_BODEN }
}

/// Erste und letzte Lage mit Wert ≥ Schwelle, als Abstand zur Spitze `spitze` (Index in `e`).
fn dauern(e: &[f64], spitze: usize, fs: f64) -> (Vec<f64>, Vec<f64>) {
    let hoechst = e[spitze];
    let (mut vor, mut nach) = (Vec::new(), Vec::new());
    for s in SCHWELLEN_DB {
        let schwelle = hoechst * 10f64.powf(s / 20.0);
        let erste = e.iter().position(|v| *v >= schwelle).unwrap_or(spitze).min(spitze);
        let letzte = e.iter().rposition(|v| *v >= schwelle).unwrap_or(spitze).max(spitze);
        vor.push((spitze - erste) as f64 / fs);
        nach.push((letzte - spitze) as f64 / fs);
    }
    (vor, nach)
}

/// Zwei Spitzen gelten als gleich hoch, wenn sie sich um weniger als diesen Anteil unterscheiden;
/// dann zählt die frühere. Ohne diese Regel entschiede bei symmetrischen Antworten die Rundung.
pub const SPITZEN_GLEICH: f64 = 1e-9;

/// Lage der Spitze: die erste Stelle, die den größten Wert bis auf [`SPITZEN_GLEICH`] erreicht.
fn spitze_von(e: &[f64]) -> usize {
    let hoechst = e.iter().copied().fold(0.0f64, f64::max);
    e.iter().position(|v| *v >= hoechst * (1.0 - SPITZEN_GLEICH)).unwrap_or(0)
}

/// Gewicht des Bands mit Mitte `fc` bei der Frequenz `f`: Gauß-Glocke über log2(f/fc).
pub fn bandgewicht(f: f64, fc: f64) -> f64 {
    let x = (f / fc).log2() / BAND_SIGMA_OKTAVEN;
    (-0.5 * x * x).exp()
}

pub(super) fn auswerten(aufnahme: &Aufnahme, vorlauf: usize, hoehe: f64, laenge: usize) -> Vorecho {
    let fall = &aufnahme.fall;
    let fs = fall.abtastrate as f64;
    let latenz = fall.latenz_gemeldet as usize;
    let h: Vec<f64> = aufnahme.antwort.l[vorlauf..vorlauf + laenge + latenz].iter().map(|v| *v as f64 / hoehe).collect();
    let t = h.len();
    let betrag: Vec<f64> = h.iter().map(|v| v.abs()).collect();
    let np = spitze_von(&betrag);
    let quadrat = |werte: &[f64]| werte.iter().map(|v| v * v).sum::<f64>();
    let gesamt = quadrat(&h);
    let (vor_s, nach_s) = dauern(&betrag, np, fs);
    let breit = Schwingen { vor_energie_db: anteil_db(quadrat(&h[..np]), gesamt), nach_energie_db: anteil_db(quadrat(&h[np + 1..]), gesamt), vor_s, nach_s };

    // Raster der Kurven: Blöcke von B Samples, je Block der größte Wert
    let block = t.div_ceil(KURVEN_PUNKTE).max(1);
    let bloecke = t.div_ceil(block);
    let block_max = |e: &dyn Fn(usize) -> f64, bezug: f64| -> Vec<f64> {
        (0..bloecke)
            .map(|b| {
                let groesster = (b * block..((b + 1) * block).min(t)).map(e).fold(0.0f64, f64::max);
                if bezug > 0.0 { db(groesster / bezug) } else { DB_BODEN }
            })
            .collect()
    };
    let huellkurve = Huellkurve { zeit_s: (0..bloecke).map(|b| ((b * block) as f64 - np as f64) / fs).collect(), pegel_db: block_max(&|n| betrag[n], betrag[np]) };

    // Bänder: Spektrum der Impulsantwort mal Bandgewicht, nur positive Frequenzen; die
    // Rücktransformation ist das analytische Signal des Bands, ihr Betrag die Hüllkurve.
    let n = (2 * t).next_power_of_two();
    let spektrum = fft_reell(h.iter().copied(), n);
    let rueck = FftPlanner::<f64>::new().plan_fft_inverse(n);
    let fuellung = n - t;
    let hinten = fuellung / 2;
    let vorn = fuellung - hinten;
    // geordnete Zeit τ = −vorn … t + hinten − 1 liegt im Puffer bei τ mod n
    let geordnet = |puffer: &[Komplex]| -> Vec<f64> { (0..n).map(|i| puffer[(i + n - vorn) % n].norm() / n as f64).collect() };
    let mut baender = Vec::new();
    for fc in BAND_MITTEN_HZ {
        if fc * 2f64.powf(1.5) >= fs / 2.0 {
            continue;
        }
        let gewicht: Vec<f64> = (0..n / 2).map(|k| if k == 0 { 0.0 } else { 2.0 * bandgewicht(k as f64 * fs / n as f64, fc) }).collect();
        // Bandfilter allein: Hüllkurve eines einzelnen Impulses bei τ = 0
        let mut puffer: Vec<Komplex> = (0..n).map(|k| if k < n / 2 { Komplex::new(gewicht[k], 0.0) } else { Komplex::new(0.0, 0.0) }).collect();
        rueck.process(&mut puffer);
        // Mitte des Puffers als τ = 0: Index n/2 + τ
        let allein: Vec<f64> = (0..n).map(|i| puffer[(i + n / 2) % n].norm() / n as f64).collect();
        let (eigen_vor, _) = dauern(&allein, n / 2, fs);
        let eigen_60 = (eigen_vor[0] * fs).round() as usize;

        let mut puffer: Vec<Komplex> = (0..n).map(|k| if k < n / 2 { spektrum[k] * gewicht[k] } else { Komplex::new(0.0, 0.0) }).collect();
        rueck.process(&mut puffer);
        let e = geordnet(&puffer);
        let nb = spitze_von(&e); // Index in der geordneten Folge; τ = nb − vorn
        if e[nb] < BAND_AB * betrag[np] {
            continue;
        }
        let gesamt_b = quadrat(&e);
        let (vor_s, nach_s) = dauern(&e, nb, fs);
        let vor_bis = nb.saturating_sub(eigen_60);
        let nach_ab = (nb + eigen_60 + 1).min(n);
        let schwingen = Schwingen { vor_energie_db: anteil_db(quadrat(&e[..vor_bis]), gesamt_b), nach_energie_db: anteil_db(quadrat(&e[nach_ab..]), gesamt_b), vor_s, nach_s };
        let hoechst = e[nb];
        baender.push(BandSchwingen { mitte_hz: fc, spitze_versatz: nb as i64 - vorn as i64 - np as i64, eigen_s: eigen_vor, schwingen, pegel_db: block_max(&|i| e[i + vorn], hoechst) });
    }

    Vorecho {
        latenz_bezug: fall.latenz_gemeldet,
        spitze: np as u32,
        spitze_wert: h[np],
        vor_latenz_energie_db: anteil_db(quadrat(&h[..latenz.min(t)]), gesamt),
        schwellen_db: SCHWELLEN_DB.to_vec(),
        breit,
        baender,
        huellkurve,
        rechts_abweichung_dbfs: rechts_abweichung(&aufnahme.antwort),
    }
}
