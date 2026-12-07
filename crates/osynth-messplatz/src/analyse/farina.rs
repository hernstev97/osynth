//! Farina-Log-Sine-Sweep (Angelo Farina, 2000): trennt lineare Impulsantwort und harmonische
//! Verzerrungs-Impulsantworten (`H2`, `H3`, `H4`, …) in einem einzigen Messdurchlauf.
use crate::analyse::fft_reell;
use crate::{DB_BODEN, db, db_leistung};
use rustfft::FftPlanner;
use rustfft::num_complex::Complex;
use std::f64::consts::PI;

/// Parameter eines Farina-Log-Sine-Sweeps.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FarinaPlan {
    pub vorlauf: usize,
    pub dauer: usize,
    pub f_start_hz: f64,
    pub f_ende_hz: f64,
    pub amplitude: f64,
    pub blende: usize,
    pub nachlauf: usize,
}

impl FarinaPlan {
    /// Standard-Sweep (20 Hz → 0,48 · fs, 2,0 s Dauer, −6 dBFS).
    pub fn standard(abtastrate: u32, dauer_s: f64, pegel_dbfs: f64) -> Self {
        let fs = abtastrate.max(1) as f64;
        let dauer = (dauer_s * fs).round().max(1024.0) as usize;
        let blende = (0.01 * fs).round().max(16.0) as usize;
        Self {
            vorlauf: (0.05 * fs).round() as usize,
            dauer,
            f_start_hz: 20.0,
            f_ende_hz: (0.48 * fs).min(22_000.0),
            amplitude: 10f64.powf(pegel_dbfs / 20.0),
            blende: blende.min(dauer / 8),
            nachlauf: (0.25 * fs).round() as usize,
        }
    }

    pub fn laenge(&self) -> usize {
        self.vorlauf + self.dauer + self.nachlauf
    }

    /// Zeitkonstante `L = T / ln(f_ende / f_start)` in Samples.
    pub fn zeitkonstante_samples(&self) -> f64 {
        self.dauer as f64 / (self.f_ende_hz / self.f_start_hz).ln()
    }

    /// Erwarteter Zeitversatz der `k`-ten Harmonischen vor der linearen Impulsantwort (in Samples, positiv).
    pub fn versatz_harmonische(&self, ordnung: usize) -> f64 {
        self.zeitkonstante_samples() * (ordnung as f64).ln()
    }
}

/// Eine aus dem Farina-Sweep entfaltete harmonische Impulsantwort.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FarinaHarmonische {
    pub ordnung: u32,
    /// Zeitversatz vor der linearen Spitze in Samples
    pub versatz_samples: usize,
    /// Energie relativ zur linearen Impulsantwort in dBc
    pub energie_dbc: f64,
    /// Spitzenamplitude relativ zur linearen Spitze in dBc
    pub spitze_dbc: f64,
    /// Extrahierte Impulsantwort dieser Ordnung
    pub ir: Vec<f64>,
}

/// Ergebnis der Farina-Entfaltung.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FarinaErgebnis {
    /// Index der linearen Hauptspitze im entfalteten Puffer (ohne Latenzabzug)
    pub lineare_spitze_index: usize,
    /// Gemessene Latenz der linearen Spitze relativ zum Soll-Nullpunkt (in Samples)
    pub latenz_samples: i64,
    /// Spitzenwert der linearen Impulsantwort
    pub lineare_spitze: f64,
    /// Lineare Impulsantwort ab `t = 0` (Länge `ir_laenge`)
    pub linear_ir: Vec<f64>,
    /// Entfaltete harmonische Impulsantworten (H2 ..= max_ordnung)
    pub harmonische: Vec<FarinaHarmonische>,
}

fn glocke(n: usize, blende: usize) -> f64 {
    0.5 * (1.0 - (PI * n as f64 / blende as f64).cos())
}

/// Erzeugt den Farina-Log-Sine-Sweep (`vorlauf` + `dauer` + `nachlauf` + `latenz` Samples).
pub fn sweep_erzeugen(abtastrate: u32, plan: &FarinaPlan, latenz: u32) -> Vec<f32> {
    let fs = abtastrate.max(1) as f64;
    let gesamt = plan.laenge() + latenz as usize;
    let mut x = vec![0.0f64; gesamt];
    let t = plan.dauer as f64 / fs;
    let lnk = (plan.f_ende_hz / plan.f_start_hz).ln();
    let vorfaktor = 2.0 * PI * plan.f_start_hz * t / lnk;
    for n in 0..plan.dauer {
        let phase = vorfaktor * ((n as f64 / plan.dauer as f64 * lnk).exp() - 1.0);
        let mut v = plan.amplitude * phase.sin();
        if n < plan.blende {
            v *= glocke(n, plan.blende);
        }
        let rest = plan.dauer - 1 - n;
        if rest < plan.blende {
            v *= glocke(rest, plan.blende);
        }
        x[plan.vorlauf + n] = v;
    }
    x.into_iter().map(|v| v as f32).collect()
}

/// Erzeugt das kalibrierte Farina-Inversfilter (`dauer` Samples): zeitgespiegelter Sweep mit
/// exponentieller Gewichtung (+6 dB/Okt in Frequenz bzw. −6 dB/Okt in Rückwärtszeit), normiert
/// auf 0 dB Übertragungsverstärkung im Nutzband (geometrische Mittenfrequenz).
pub fn invers_erzeugen(abtastrate: u32, plan: &FarinaPlan) -> Vec<f64> {
    let fs = abtastrate.max(1) as f64;
    let t = plan.dauer as f64 / fs;
    let lnk = (plan.f_ende_hz / plan.f_start_hz).ln();
    let vorfaktor = 2.0 * PI * plan.f_start_hz * t / lnk;

    let mut sweep = vec![0.0f64; plan.dauer];
    let mut inv = vec![0.0f64; plan.dauer];
    for n in 0..plan.dauer {
        let u = n as f64 / plan.dauer as f64;
        let phase = vorfaktor * ((u * lnk).exp() - 1.0);
        let mut s = plan.amplitude * phase.sin();
        if n < plan.blende {
            s *= glocke(n, plan.blende);
        }
        let rest = plan.dauer - 1 - n;
        if rest < plan.blende {
            s *= glocke(rest, plan.blende);
        }
        sweep[n] = s;
        // Zeitgespiegelt mit Gewicht proportional zu f(n) / f_start = exp(u * lnk)
        let gewicht = (u * lnk).exp();
        inv[plan.dauer - 1 - n] = s * gewicht;
    }

    // Normierung über die lineare Faltung im Frequenzbereich an der geometrischen Mittenfrequenz
    let n_fft = (2 * plan.dauer).next_power_of_two();
    let ss = fft_reell(sweep.iter().copied(), n_fft);
    let ii = fft_reell(inv.iter().copied(), n_fft);
    let f_mitte = (plan.f_start_hz * plan.f_ende_hz).sqrt();
    let k_mitte = ((f_mitte * n_fft as f64 / fs).round() as usize).clamp(1, n_fft / 2 - 1);
    let mut mittel_betrag = 0.0f64;
    let mut zaehler = 0usize;
    let spanne = (k_mitte / 10).max(4);
    for k in k_mitte.saturating_sub(spanne).max(1)..=(k_mitte + spanne).min(n_fft / 2 - 1) {
        mittel_betrag += (ss[k] * ii[k]).norm();
        zaehler += 1;
    }
    let norm = if zaehler > 0 && mittel_betrag > 0.0 { mittel_betrag / zaehler as f64 } else { 1.0 };
    for v in &mut inv {
        *v /= norm;
    }
    inv
}

/// Entfaltet die Antwort eines Systems auf [`sweep_erzeugen`] mit [`invers_erzeugen`] und trennt
/// die lineare Impulsantwort von den harmonischen Impulsantworten (`H2..=max_ordnung`).
pub fn entfalten(antwort: &[f32], abtastrate: u32, plan: &FarinaPlan, max_ordnung: usize, ir_laenge: usize) -> FarinaErgebnis {
    let inv = invers_erzeugen(abtastrate, plan);
    let n_fft = (antwort.len() + inv.len()).next_power_of_two();
    let yy = fft_reell(antwort.iter().map(|v| *v as f64), n_fft);
    let ii = fft_reell(inv.iter().copied(), n_fft);
    let mut prod: Vec<Complex<f64>> = yy.iter().zip(&ii).map(|(y, i)| y * i).collect();
    FftPlanner::<f64>::new().plan_fft_inverse(n_fft).process(&mut prod);
    let scale = 1.0 / n_fft as f64;
    let gesamt: Vec<f64> = prod.iter().map(|c| c.re * scale).collect();

    // Soll-Nullpunkt der linearen Impulsantwort: vorlauf + dauer - 1
    let nullpunkt = plan.vorlauf + plan.dauer - 1;
    // Hauptspitze um den Nullpunkt herum suchen (erlaubt positive Latenz bis nachlauf + halbe Antwort)
    let such_von = nullpunkt.saturating_sub(plan.dauer / 20);
    let such_bis = (nullpunkt + plan.nachlauf + antwort.len() / 4).min(gesamt.len());
    let mut spitze_idx = nullpunkt.min(gesamt.len().saturating_sub(1));
    let mut spitze_abs = 0.0f64;
    for (i, &v) in gesamt.iter().enumerate().take(such_bis).skip(such_von) {
        if v.abs() > spitze_abs {
            spitze_abs = v.abs();
            spitze_idx = i;
        }
    }

    let ir_n = ir_laenge.max(64).min(gesamt.len().saturating_sub(spitze_idx));
    let linear_ir: Vec<f64> = gesamt[spitze_idx..spitze_idx + ir_n].to_vec();
    let lin_energie: f64 = linear_ir.iter().map(|v| v * v).sum();

    // Harmonische Impulsantworten liegen bei `spitze_idx - L * ln(k)`
    let mut harmonische = Vec::new();
    for k in 2..=max_ordnung.max(2) {
        let versatz = plan.versatz_harmonische(k).round() as usize;
        if versatz >= spitze_idx {
            continue;
        }
        let mitte = spitze_idx - versatz;
        // Fensterbreite: höchstens die halbe Distanz zum nächsten Nachbarn (k+1)
        let abstand_nachbar = (plan.versatz_harmonische(k + 1) - plan.versatz_harmonische(k)).round().max(16.0) as usize;
        let vor = (abstand_nachbar / 3).min(mitte).min(512);
        let nach = (abstand_nachbar / 2).min(gesamt.len().saturating_sub(mitte)).min(1024);
        let fenster = &gesamt[mitte - vor..mitte + nach];
        let h_energie: f64 = fenster.iter().map(|v| v * v).sum();
        let h_spitze = fenster.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        let energie_dbc = if lin_energie > 0.0 && h_energie > 0.0 { db_leistung(h_energie / lin_energie) } else { DB_BODEN };
        let spitze_dbc = if spitze_abs > 0.0 && h_spitze > 0.0 { db(h_spitze / spitze_abs) } else { DB_BODEN };
        harmonische.push(FarinaHarmonische { ordnung: k as u32, versatz_samples: versatz, energie_dbc, spitze_dbc, ir: fenster.to_vec() });
    }

    FarinaErgebnis {
        lineare_spitze_index: spitze_idx,
        latenz_samples: spitze_idx as i64 - nullpunkt as i64,
        lineare_spitze: gesamt[spitze_idx],
        linear_ir,
        harmonische,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identitaet_und_verzoegerung_ergeben_sauberen_impuls() {
        let fs = 48_000u32;
        let plan = FarinaPlan::standard(fs, 1.0, -6.0);
        let x = sweep_erzeugen(fs, &plan, 0);
        let e = entfalten(&x, fs, &plan, 4, 512);
        assert_eq!(e.latenz_samples, 0);
        // Bandbegrenzter Sweep (20 Hz..22 kHz bei 48 kHz) liefert eine Sinc-Spitze ≈ 0,88
        assert!(e.lineare_spitze > 0.80 && e.lineare_spitze <= 1.05, "Spitze {}", e.lineare_spitze);
        // Übertragungsfunktion Sweep * Inversfilter im Durchlassband (100 Hz, 1 kHz, 10 kHz) ≈ 0,0 dB
        let inv = invers_erzeugen(fs, &plan);
        let n_fft = (x.len() + inv.len()).next_power_of_two();
        let xx = fft_reell(x.iter().map(|&v| v as f64), n_fft);
        let ii = fft_reell(inv.iter().copied(), n_fft);
        for &f in &[100.0f64, 1000.0, 10_000.0] {
            let k = (f * n_fft as f64 / fs as f64).round() as usize;
            let db_f = db((xx[k] * ii[k]).norm());
            assert!(db_f.abs() < 0.15, "Durchlassband bei {f} Hz muss 0 dB sein, ist {db_f:.3} dB");
        }
        for h in &e.harmonische {
            assert!(h.energie_dbc < -50.0, "Identität darf keine H{} erzeugen: {:.1} dBc", h.ordnung, h.energie_dbc);
        }

        // Reine Verzögerung um 73 Samples
        let lat = 73usize;
        let mut y = vec![0.0f32; x.len() + lat];
        y[lat..].copy_from_slice(&x);
        let e2 = entfalten(&y, fs, &plan, 3, 512);
        assert_eq!(e2.latenz_samples, lat as i64);
    }

    #[test]
    fn trennt_lineare_antwort_und_h2_h3_verzerrung() {
        let fs = 48_000u32;
        let plan = FarinaPlan::standard(fs, 1.5, -6.0);
        let x = sweep_erzeugen(fs, &plan, 0);
        // Nichtlinearität mit deutlichem quadratischem (H2) und kubischem (H3) Anteil
        let y: Vec<f32> = x
            .iter()
            .map(|&v| {
                let s = v as f64;
                (s + 0.15 * s * s + 0.10 * s * s * s) as f32
            })
            .collect();
        let e = entfalten(&y, fs, &plan, 4, 512);
        assert_eq!(e.latenz_samples, 0);
        let h2 = e.harmonische.iter().find(|h| h.ordnung == 2).unwrap();
        let h3 = e.harmonische.iter().find(|h| h.ordnung == 3).unwrap();
        let h4 = e.harmonische.iter().find(|h| h.ordnung == 4).unwrap();
        assert!(h2.energie_dbc > -35.0, "H2 muss deutlich sichtbar sein: {:.1} dBc", h2.energie_dbc);
        assert!(h3.energie_dbc > -45.0, "H3 muss deutlich sichtbar sein: {:.1} dBc", h3.energie_dbc);
        assert!(h2.energie_dbc > h4.energie_dbc + 20.0, "H2 ({:.1}) muss klar über H4 ({:.1}) liegen", h2.energie_dbc, h4.energie_dbc);
    }
}
