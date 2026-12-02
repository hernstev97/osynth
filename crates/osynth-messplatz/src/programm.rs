//! Das Programmsignal: ein deterministisches, programmähnliches Testsignal (Schlagzeug, Bass,
//! Flächen, Melodie; wechselnde Lautheit; links und rechts verschieden). Die Beschreibung steht
//! in `docs/messplatz-verfahren.md`, Abschnitt „Programmsignal“; dieser Code ist ihre Umsetzung.
//!
//! Es gibt keinen Zufall außer dem Generator [`Zufall`] mit festem Startwert: gleiche Abtastrate,
//! Länge, Pegel und Saat ergeben dieselben Samples. Die Python-Gegenprobe erzeugt das Signal
//! nicht selbst, sie liest `stimulus.wav`.
use crate::aufnahme::Stereo;
use std::f64::consts::PI;

/// Gesamtverstärkung bei `pegel_db` = 0. Damit liegt die Sample-Spitze des Signals bei etwa
/// −3 dBFS (gemessen, siehe Test `spitze_bei_minus_3_dbfs`).
pub const GRUNDPEGEL: f64 = 0.36;

/// Verstärkung je Takt in dB, wiederholt alle acht Takte: leise Strophe, Aufbau, laut, fast
/// Stille, laut.
pub const TAKT_PEGEL_DB: [f64; 8] = [-12.0, -12.0, -4.0, -4.0, 0.0, 0.0, -20.0, 0.0];

/// Grundtöne des Basses je Schlag im Takt (Hz).
const BASS_HZ: [f64; 4] = [55.0, 55.0, 65.406, 48.999];

/// Akkorde der Fläche je Takt (Hz), wiederholt alle vier Takte.
const AKKORDE_HZ: [[f64; 3]; 4] = [[220.0, 277.18, 329.63], [196.0, 246.94, 293.66], [174.61, 220.0, 261.63], [196.0, 246.94, 329.63]];

/// Halbtonschritte der Melodie über 440 Hz, aus denen der Generator je Achtel einen wählt.
const MELODIE_HALBTOENE: [f64; 6] = [0.0, 3.0, 5.0, 7.0, 10.0, 12.0];

/// SplitMix64: ganzzahlig, überall gleich.
pub struct Zufall(pub u64);

impl Zufall {
    pub fn naechste(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Gleichverteilt in [−1, 1).
    pub fn gleich(&mut self) -> f64 {
        (self.naechste() >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    }
}

/// Summe der ersten `n` Teiltöne mit Gewicht 1/h^`abfall`, Phase `x` in Perioden des Grundtons.
fn teiltoene(x: f64, n: usize, abfall: f64) -> f64 {
    (1..=n).map(|h| (2.0 * PI * h as f64 * x).sin() / (h as f64).powf(abfall)).sum()
}

/// Programmsignal mit `laenge` Samples bei `abtastrate`. `pegel_db` verschiebt den Pegel,
/// `saat` den Zufall (Rauschen von Snare und Hi-Hat, Tonfolge der Melodie).
pub fn erzeugen(abtastrate: u32, laenge: usize, pegel_db: f64, saat: u64) -> Stereo {
    let fs = abtastrate as f64;
    let schlag = (abtastrate as usize / 2).max(1); // 120 Schläge je Minute
    let achtel = (schlag / 2).max(1);
    let takt = 4 * schlag;
    let mut rauschen = Zufall(saat);
    let mut wahl = Zufall(saat ^ 0x5EED_0000_0000_0001);
    let achtel_anzahl = laenge / achtel + 1;
    let melodie: Vec<f64> = (0..achtel_anzahl).map(|_| 440.0 * 2f64.powf(MELODIE_HALBTOENE[(wahl.naechste() % 6) as usize] / 12.0)).collect();
    let gesamt = GRUNDPEGEL * 10f64.powf(pegel_db / 20.0);
    let takt_faktor: Vec<f64> = TAKT_PEGEL_DB.iter().map(|d| 10f64.powf(d / 20.0)).collect();

    let (mut l, mut r) = (Vec::with_capacity(laenge), Vec::with_capacity(laenge));
    // Rauschen des Samples davor (für die Differenzfilter)
    let (mut wa_alt, mut wb_alt, mut wh_alt) = (0.0f64, 0.0f64, 0.0f64);
    for n in 0..laenge {
        // drei Zufallswerte je Sample, immer in dieser Reihenfolge
        let (wa, wb, wh) = (rauschen.gleich(), rauschen.gleich(), rauschen.gleich());
        let nr_schlag = n / schlag;
        let im_takt = nr_schlag % 4;
        let nr_takt = n / takt;
        let t_schlag = (n % schlag) as f64 / fs;
        let t_takt = (n % takt) as f64 / fs;
        let nr_achtel = n / achtel;
        let t_achtel = (n % achtel) as f64 / fs;
        let (mut xl, mut xr) = (0.0f64, 0.0f64);

        // 1. Bassdrum auf jedem Schlag: Sinus, der von 120 auf 45 Hz fällt, dazu ein Klick
        if t_schlag < 0.25 {
            let phase = 45.0 * t_schlag + (120.0 - 45.0) * 0.03 * (1.0 - (-t_schlag / 0.03).exp());
            let mut k = 0.6 * (-t_schlag / 0.08).exp() * (2.0 * PI * phase).sin();
            if t_schlag < 0.002 {
                k += 0.3 * (1.0 - t_schlag / 0.002);
            }
            xl += k;
            xr += k;
        }
        // 2. Snare auf Schlag 2 und 4: gefärbtes Rauschen (Mitte und Seite) und ein Ton bei 190 Hz
        if (im_takt == 1 || im_takt == 3) && t_schlag < 0.2 {
            let h = 0.35 * (-t_schlag / 0.05).exp();
            let (ma, mb) = (wa - 0.6 * wa_alt, wb - 0.6 * wb_alt);
            let ton = 0.2 * (-t_schlag / 0.03).exp() * (2.0 * PI * 190.0 * t_schlag).sin();
            xl += h * (ma + 0.5 * mb) + ton;
            xr += h * (ma - 0.5 * mb) + ton;
        }
        // 3. Hi-Hat auf jedem Achtel, abwechselnd links und rechts betont
        if t_achtel < 0.05 {
            let h = 0.12 * (-t_achtel / 0.012).exp() * (wh - wh_alt);
            let (pl, pr) = if nr_achtel.is_multiple_of(2) { (0.8, 0.3) } else { (0.3, 0.8) };
            xl += pl * h;
            xr += pr * h;
        }
        // 4. Bass: sechs Teiltöne, je Schlag ein Ton
        {
            let huelle = (t_schlag / 0.005).min(1.0) * (-t_schlag / 0.6).exp();
            let b = 0.25 * huelle * teiltoene(BASS_HZ[im_takt] * t_schlag, 6, 1.0);
            xl += b;
            xr += b;
        }
        // 5. Fläche: drei Töne mit je acht Teiltönen, links 0,3 % höher, rechts 0,3 % tiefer
        {
            let dauer = takt as f64 / fs;
            let huelle = (t_takt / 0.05).min(1.0).min(((dauer - t_takt) / 0.05).max(0.0));
            for f in AKKORDE_HZ[nr_takt % 4] {
                xl += 0.07 * huelle * teiltoene(f * 1.003 * t_takt, 8, 1.2);
                xr += 0.07 * huelle * teiltoene(f * 0.997 * t_takt, 8, 1.2);
            }
        }
        // 6. Melodie: je Achtel ein Ton aus der Zufallsfolge, rechts lauter
        {
            let huelle = (t_achtel / 0.003).min(1.0) * (-t_achtel / 0.15).exp();
            let m = 0.1 * huelle * teiltoene(melodie[nr_achtel] * t_achtel, 5, 1.0);
            xl += 0.6 * m;
            xr += m;
        }
        let g = gesamt * takt_faktor[nr_takt % 8];
        l.push((g * xl) as f32);
        r.push((g * xr) as f32);
        (wa_alt, wb_alt, wh_alt) = (wa, wb, wh);
    }
    Stereo { l, r }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gleiche_saat_gleiche_samples() {
        let a = erzeugen(48_000, 20_000, 0.0, 7);
        let b = erzeugen(48_000, 20_000, 0.0, 7);
        assert_eq!(a, b);
        let c = erzeugen(48_000, 20_000, 0.0, 8);
        assert_ne!(a, c);
        // links und rechts sind verschieden
        assert!(a.l.iter().zip(&a.r).any(|(x, y)| x != y));
    }

    #[test]
    fn spitze_bei_minus_3_dbfs() {
        // 16 s = alle acht Takte
        let s = erzeugen(48_000, 16 * 48_000, 0.0, 1);
        let spitze = s.l.iter().chain(&s.r).fold(0.0f32, |a, v| a.max(v.abs()));
        let db = 20.0 * (spitze as f64).log10();
        assert!((-4.5..=-1.5).contains(&db), "Sample-Spitze {db:.2} dBFS");
        // der leise Takt (Takt 7) ist deutlich leiser als der laute (Takt 5)
        let rms = |von: usize| (s.l[von..von + 96_000].iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / 96_000.0).sqrt();
        assert!(rms(4 * 96_000) > 5.0 * rms(6 * 96_000));
    }
}
