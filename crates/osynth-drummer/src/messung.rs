//! Messungen an Klängen. Die Werks-Klänge lassen sich im Test nicht anhören,
//! also werden sie gemessen: Pegel, Gleichanteil, Schwerpunkt im Spektrum,
//! Grundton, Ausklingzeit.

use std::f64::consts::PI;

/// Spitzenwert (linear).
pub fn spitze(x: &[f32]) -> f32 {
    x.iter().fold(0.0, |m, s| m.max(s.abs()))
}

/// Pegel eines linearen Werts in dB (1,0 = 0 dB).
pub fn db(wert: f64) -> f64 {
    20.0 * wert.max(1e-12).log10()
}

/// Spitzenpegel in dBFS.
pub fn spitze_dbfs(x: &[f32]) -> f64 {
    db(f64::from(spitze(x)))
}

/// Effektivwert über den ganzen Klang in dBFS.
pub fn rms_dbfs(x: &[f32]) -> f64 {
    if x.is_empty() {
        return db(0.0);
    }
    let summe: f64 = x.iter().map(|s| f64::from(*s).powi(2)).sum();
    db((summe / x.len() as f64).sqrt())
}

/// Gleichanteil (Mittelwert, linear).
pub fn gleichanteil(x: &[f32]) -> f64 {
    if x.is_empty() {
        return 0.0;
    }
    x.iter().map(|s| f64::from(*s)).sum::<f64>() / x.len() as f64
}

/// Leistungsspektrum (Betragsquadrat) bis zur halben Abtastrate, dazu die Breite
/// eines Fachs in Hz. Der Klang wird auf die nächste Zweierpotenz mit Nullen
/// aufgefüllt; `fenster` legt vorher ein Hann-Fenster darüber.
pub fn spektrum(x: &[f32], abtastrate: u32, fenster: bool) -> (Vec<f64>, f64) {
    let n = x.len().max(2).next_power_of_two();
    let mut re = vec![0.0f64; n];
    let mut im = vec![0.0f64; n];
    for (i, s) in x.iter().enumerate() {
        let w = if fenster && x.len() > 1 {
            0.5 - 0.5 * (2.0 * PI * i as f64 / (x.len() - 1) as f64).cos()
        } else {
            1.0
        };
        re[i] = f64::from(*s) * w;
    }
    fft(&mut re, &mut im);
    let leistung = (0..n / 2).map(|k| re[k] * re[k] + im[k] * im[k]).collect();
    (leistung, f64::from(abtastrate) / n as f64)
}

/// Schwerpunkt des Spektrums in Hz (nach Leistung gewichtet).
pub fn schwerpunkt_hz(x: &[f32], abtastrate: u32) -> f64 {
    let (leistung, breite) = spektrum(x, abtastrate, false);
    let summe: f64 = leistung.iter().sum();
    if summe <= 0.0 {
        return 0.0;
    }
    leistung
        .iter()
        .enumerate()
        .map(|(k, p)| k as f64 * breite * p)
        .sum::<f64>()
        / summe
}

/// Anteil der Energie zwischen `von` und `bis` Hz an der gesamten Energie (0…1).
pub fn band_anteil(x: &[f32], abtastrate: u32, von: f64, bis: f64) -> f64 {
    let (leistung, breite) = spektrum(x, abtastrate, false);
    let summe: f64 = leistung.iter().sum();
    if summe <= 0.0 {
        return 0.0;
    }
    leistung
        .iter()
        .enumerate()
        .filter(|(k, _)| (von..bis).contains(&(*k as f64 * breite)))
        .map(|(_, p)| p)
        .sum::<f64>()
        / summe
}

/// Stärkste Frequenz im Ausschnitt `ab_s`…`bis_s` des Klangs, gesucht zwischen
/// `f_von` und `f_bis` Hz. Für den Grundton von Kick und Toms misst man im
/// Ausklang, wenn die Tonhöhe angekommen ist.
pub fn grundton_hz(x: &[f32], abtastrate: u32, ab_s: f64, bis_s: f64, f_von: f64, f_bis: f64) -> f64 {
    let sr = f64::from(abtastrate);
    let a = ((ab_s * sr) as usize).min(x.len());
    let b = ((bis_s * sr) as usize).clamp(a, x.len());
    let ausschnitt = &x[a..b];
    if ausschnitt.len() < 16 {
        return 0.0;
    }
    // Mit Nullen auf mindestens 2^17 auffüllen: feinere Fächer (0,37 Hz bei 48 kHz).
    let mut gefuellt = vec![0.0f32; ausschnitt.len().max(1 << 17)];
    let fensterlaenge = ausschnitt.len();
    for (i, s) in ausschnitt.iter().enumerate() {
        let w = 0.5 - 0.5 * (2.0 * PI * i as f64 / (fensterlaenge - 1) as f64).cos();
        gefuellt[i] = (f64::from(*s) * w) as f32;
    }
    let (leistung, breite) = spektrum(&gefuellt, abtastrate, false);
    let k_von = ((f_von / breite) as usize).max(1);
    let k_bis = ((f_bis / breite) as usize).min(leistung.len() - 2);
    let Some(k) = (k_von..=k_bis).max_by(|a, b| leistung[*a].total_cmp(&leistung[*b])) else {
        return 0.0;
    };
    // Parabel durch die drei Fächer um das Maximum.
    let (l, m, r) = (
        leistung[k - 1].max(1e-30).ln(),
        leistung[k].max(1e-30).ln(),
        leistung[k + 1].max(1e-30).ln(),
    );
    let nenner = l - 2.0 * m + r;
    let versatz = if nenner.abs() > 1e-12 {
        0.5 * (l - r) / nenner
    } else {
        0.0
    };
    (k as f64 + versatz) * breite
}

/// Zeit in Sekunden vom lautesten Moment, bis der Klang dauerhaft um `abfall_db`
/// leiser ist. Gemessen an der Hüllkurve (Spitzen in Fenstern von 2 ms).
pub fn ausklingzeit_s(x: &[f32], abtastrate: u32, abfall_db: f64) -> f64 {
    let fenster = (abtastrate as usize / 500).max(1);
    let huelle: Vec<f32> = x.chunks(fenster).map(spitze).collect();
    let Some((lautestes, &max)) = huelle
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
    else {
        return 0.0;
    };
    let grenze = f64::from(max) * 10f64.powf(-abfall_db / 20.0);
    let letztes = huelle
        .iter()
        .rposition(|h| f64::from(*h) > grenze)
        .unwrap_or(lautestes);
    (letztes + 1 - lautestes) as f64 * fenster as f64 / f64::from(abtastrate)
}

/// Zeit in Sekunden vom Anfang bis zum lautesten Sample (Einschwingzeit).
pub fn anstieg_s(x: &[f32], abtastrate: u32) -> f64 {
    let max = spitze(x);
    let index = x.iter().position(|s| s.abs() >= max).unwrap_or(0);
    index as f64 / f64::from(abtastrate)
}

/// Schnelle Fourier-Transformation (Radix 2, an Ort und Stelle).
/// Die Länge muss eine Zweierpotenz sein.
fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    debug_assert!(n.is_power_of_two() && im.len() == n);
    // Bit-Umkehr
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut laenge = 2;
    while laenge <= n {
        let winkel = -2.0 * PI / laenge as f64;
        let (w_re, w_im) = (winkel.cos(), winkel.sin());
        for anfang in (0..n).step_by(laenge) {
            let (mut c_re, mut c_im) = (1.0, 0.0);
            for k in 0..laenge / 2 {
                let (a, b) = (anfang + k, anfang + k + laenge / 2);
                let t_re = re[b] * c_re - im[b] * c_im;
                let t_im = re[b] * c_im + im[b] * c_re;
                re[b] = re[a] - t_re;
                im[b] = im[a] - t_im;
                re[a] += t_re;
                im[a] += t_im;
                let neu_re = c_re * w_re - c_im * w_im;
                c_im = c_re * w_im + c_im * w_re;
                c_re = neu_re;
            }
        }
        laenge <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sinus(frequenz: f64, dauer_s: f64, pegel: f64) -> Vec<f32> {
        (0..(dauer_s * 48_000.0) as usize)
            .map(|i| (pegel * (2.0 * PI * frequenz * i as f64 / 48_000.0).sin()) as f32)
            .collect()
    }

    #[test]
    fn grundton_eines_sinus() {
        for f in [47.0, 52.5, 110.0, 440.0] {
            let x = sinus(f, 0.5, 0.5);
            let gemessen = grundton_hz(&x, 48_000, 0.05, 0.45, 20.0, 2000.0);
            assert!((gemessen - f).abs() < 0.5, "{f} Hz gemessen als {gemessen}");
        }
    }

    #[test]
    fn schwerpunkt_und_band_eines_sinus() {
        let x = sinus(1000.0, 0.5, 0.5);
        let s = schwerpunkt_hz(&x, 48_000);
        assert!((s - 1000.0).abs() < 20.0, "Schwerpunkt {s}");
        assert!(band_anteil(&x, 48_000, 900.0, 1100.0) > 0.98);
        assert!(band_anteil(&x, 48_000, 2000.0, 24_000.0) < 0.01);
    }

    #[test]
    fn pegel_und_gleichanteil() {
        let x = sinus(100.0, 1.0, 0.5);
        assert!((spitze_dbfs(&x) + 6.02).abs() < 0.05);
        assert!((rms_dbfs(&x) + 9.03).abs() < 0.05);
        assert!(gleichanteil(&x).abs() < 1e-6);
        let versetzt: Vec<f32> = x.iter().map(|s| s + 0.1).collect();
        assert!((gleichanteil(&versetzt) - 0.1).abs() < 1e-6);
    }

    #[test]
    fn ausklingzeit_einer_abklingenden_schwingung() {
        // Zeitkonstante 0,1 s: −40 dB nach 0,1 · ln(100) = 0,46 s.
        let x: Vec<f32> = (0..48_000)
            .map(|i| {
                let t = i as f64 / 48_000.0;
                ((2.0 * PI * 200.0 * t).sin() * (-t / 0.1).exp()) as f32
            })
            .collect();
        let t = ausklingzeit_s(&x, 48_000, 40.0);
        assert!((t - 0.46).abs() < 0.02, "Ausklingzeit {t}");
    }
}
