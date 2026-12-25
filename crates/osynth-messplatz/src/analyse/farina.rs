//! Farina-Log-Sine-Sweep (Angelo Farina, 2000): trennt lineare Impulsantwort und harmonische
//! Verzerrungs-Impulsantworten (`H2`, `H3`, `H4`, …) in einem einzigen Messdurchlauf.
use crate::analyse::{fft_plan_rueckwaerts, fft_plan_vorwaerts, fft_reell_paar_halb};
use crate::{DB_BODEN, db, db_leistung};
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

    pub fn gueltig(&self) -> bool {
        self.dauer >= 2
            && self.f_start_hz.is_finite()
            && self.f_ende_hz.is_finite()
            && self.f_start_hz > 0.0
            && self.f_ende_hz > self.f_start_hz
            && self.amplitude.is_finite()
            && self.amplitude > 0.0
    }

    pub fn laenge(&self) -> usize {
        self.vorlauf + self.dauer + self.nachlauf
    }

    /// Zeitkonstante `L = T / ln(f_ende / f_start)` in Samples.
    pub fn zeitkonstante_samples(&self) -> f64 {
        if !self.gueltig() {
            return 0.0;
        }
        self.dauer as f64 / (self.f_ende_hz / self.f_start_hz).ln()
    }

    /// Erwarteter Zeitversatz der `k`-ten Harmonischen vor der linearen Impulsantwort (in Samples, positiv).
    pub fn versatz_harmonische(&self, ordnung: usize) -> f64 {
        if ordnung < 2 {
            return 0.0;
        }
        self.zeitkonstante_samples() * (ordnung as f64).ln()
    }
}

/// Eine aus dem Farina-Sweep entfaltete harmonische Impulsantwort.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FarinaHarmonische {
    pub ordnung: u32,
    /// Zeitversatz vor der linearen Spitze in Samples
    pub versatz_samples: usize,
    /// Energie relativ zur symmetrisch integrierten linearen Impulsantwort in dBc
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
    /// Anzahl der Vorlauf-Samples vor `t = 0` in [`linear_ir`] (erhält Pre-Ringing / linken Sinc-Ast)
    pub vorlauf_samples: usize,
    /// Symmetrisch ausgeschnittene lineare Impulsantwort (`linear_ir[vorlauf_samples]` = Hauptspitze)
    pub linear_ir: Vec<f64>,
    /// Entfaltete harmonische Impulsantworten (H2 ..= max_ordnung)
    pub harmonische: Vec<FarinaHarmonische>,
}

fn glocke(n: usize, blende: usize) -> f64 {
    0.5 * (1.0 - (PI * n as f64 / blende as f64).cos())
}

/// Erzeugt den Farina-Log-Sine-Sweep (`vorlauf` + `dauer` + `nachlauf` + `latenz` Samples).
/// Bei ungültigem Plan (`dauer == 0` oder `f_ende_hz <= f_start_hz`) wird ein leerer Vektor geliefert.
pub fn sweep_erzeugen(abtastrate: u32, plan: &FarinaPlan, latenz: u32) -> Vec<f32> {
    if abtastrate == 0 || !plan.gueltig() {
        return Vec::new();
    }
    let fs = abtastrate as f64;
    let gesamt = plan.laenge() + latenz as usize;
    let mut x = vec![0.0f64; gesamt];
    let t = plan.dauer as f64 / fs;
    let lnk = (plan.f_ende_hz / plan.f_start_hz).ln();
    let vorfaktor = 2.0 * PI * plan.f_start_hz * t / lnk;
    let blende = plan.blende.min(plan.dauer / 2);
    for n in 0..plan.dauer {
        let phase = vorfaktor * ((n as f64 / plan.dauer as f64 * lnk).exp() - 1.0);
        let mut v = plan.amplitude * phase.sin();
        if blende > 0 && n < blende {
            v *= glocke(n, blende);
        }
        let rest = plan.dauer - 1 - n;
        if blende > 0 && rest < blende {
            v *= glocke(rest, blende);
        }
        x[plan.vorlauf + n] = v;
    }
    x.into_iter().map(|v| v as f32).collect()
}

/// Erzeugt das kalibrierte Farina-Inversfilter (`dauer` Samples): zeitgespiegelter Sweep mit
/// exponentieller Gewichtung (+6 dB/Okt in Frequenz bzw. −6 dB/Okt in Rückwärtszeit), normiert
/// auf 0 dB Übertragungsverstärkung im Nutzband (geometrische Mittenfrequenz).
pub fn invers_erzeugen(abtastrate: u32, plan: &FarinaPlan) -> Vec<f64> {
    if abtastrate == 0 || !plan.gueltig() {
        return Vec::new();
    }
    let fs = abtastrate as f64;
    let t = plan.dauer as f64 / fs;
    let lnk = (plan.f_ende_hz / plan.f_start_hz).ln();
    let vorfaktor = 2.0 * PI * plan.f_start_hz * t / lnk;
    let blende = plan.blende.min(plan.dauer / 2);

    let mut sweep = vec![0.0f64; plan.dauer];
    let mut inv = vec![0.0f64; plan.dauer];
    for n in 0..plan.dauer {
        let u = n as f64 / plan.dauer as f64;
        let phase = vorfaktor * ((u * lnk).exp() - 1.0);
        let mut s = plan.amplitude * phase.sin();
        if blende > 0 && n < blende {
            s *= glocke(n, blende);
        }
        let rest = plan.dauer - 1 - n;
        if blende > 0 && rest < blende {
            s *= glocke(rest, blende);
        }
        sweep[n] = s;
        let gewicht = (u * lnk).exp();
        inv[plan.dauer - 1 - n] = s * gewicht;
    }

    let n_fft = (2 * plan.dauer).next_power_of_two();
    let (ss, ii) = fft_reell_paar_halb(sweep.iter().copied(), inv.iter().copied(), n_fft);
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
/// die symmetrisch gefensterte lineare Impulsantwort (inkl. Pre-Ringing / linkem Sinc-Ast) von den
/// harmonischen Impulsantworten (`H2..=max_ordnung`).
pub fn entfalten(antwort: &[f32], abtastrate: u32, plan: &FarinaPlan, max_ordnung: usize, ir_laenge: usize) -> FarinaErgebnis {
    if abtastrate == 0 || !plan.gueltig() || antwort.is_empty() {
        return FarinaErgebnis { lineare_spitze_index: 0, latenz_samples: 0, lineare_spitze: 0.0, vorlauf_samples: 0, linear_ir: Vec::new(), harmonische: Vec::new() };
    }
    let inv = invers_erzeugen(abtastrate, plan);
    let n_fft = (antwort.len() + inv.len()).next_power_of_two();
    // Antwort und Inversfilter gemeinsam in eine komplexe Vorwärts-FFT packen und Produkt direkt in-place bilden
    let mut buf = vec![Complex::new(0.0, 0.0); n_fft];
    for (dst, &v) in buf.iter_mut().zip(antwort) {
        if v.is_finite() {
            dst.re = v as f64;
        }
    }
    for (dst, &v) in buf.iter_mut().zip(&inv) {
        dst.im = v;
    }
    let fwd = fft_plan_vorwaerts(n_fft);
    let bwd = fft_plan_rueckwaerts(n_fft);
    let mut scratch = vec![Complex::new(0.0, 0.0); fwd.get_inplace_scratch_len().max(bwd.get_inplace_scratch_len())];
    fwd.process_with_scratch(&mut buf, &mut scratch);

    let halb = n_fft / 2;
    buf[0] = Complex::new(buf[0].re * buf[0].im, 0.0);
    if halb > 0 {
        buf[halb] = Complex::new(buf[halb].re * buf[halb].im, 0.0);
    }
    for k in 1..halb {
        let z1 = buf[k];
        let z2 = buf[n_fft - k];
        let yk = Complex::new(0.5 * (z1.re + z2.re), 0.5 * (z1.im - z2.im));
        let ik = Complex::new(0.5 * (z1.im + z2.im), 0.5 * (z2.re - z1.re));
        let prod = yk * ik;
        buf[k] = prod;
        buf[n_fft - k] = prod.conj();
    }
    bwd.process_with_scratch(&mut buf, &mut scratch);
    let scale = 1.0 / n_fft as f64;
    let gesamt: Vec<f64> = buf.iter().map(|c| c.re * scale).collect();

    let nullpunkt = plan.vorlauf + plan.dauer - 1;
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

    // Symmetrisches Fenster um `spitze_idx`: bewahrt den linken Sinc-Ast und Pre-Ringing
    // (ohne Übersprechen in H2 bei `spitze_idx - L * ln(2)`).
    let max_vor = ((plan.versatz_harmonische(2) / 3.0).floor().max(0.0) as usize).min(512).min(spitze_idx);
    let ir_nach = ir_laenge.max(64).min(gesamt.len().saturating_sub(spitze_idx));
    let linear_ir: Vec<f64> = gesamt[spitze_idx - max_vor..spitze_idx + ir_nach].to_vec();
    let lin_energie: f64 = linear_ir.iter().map(|v| v * v).sum();

    let mut harmonische = Vec::new();
    for k in 2..=max_ordnung.max(2) {
        let versatz = plan.versatz_harmonische(k).round() as usize;
        if versatz >= spitze_idx {
            continue;
        }
        let mitte = spitze_idx - versatz;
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
        vorlauf_samples: max_vor,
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
        assert!(e.vorlauf_samples > 64);
        assert_eq!(e.linear_ir[e.vorlauf_samples], e.lineare_spitze);
        assert!(e.lineare_spitze > 0.80 && e.lineare_spitze <= 1.05, "Spitze {}", e.lineare_spitze);

        // Mit symmetrischem Vorlauf trifft auch `FFT(linear_ir)` bei 1 kHz exakt 0 dB!
        let n_ir = e.linear_ir.len().next_power_of_two();
        let spec = crate::analyse::fft_reell_halb(e.linear_ir.iter().copied(), n_ir);
        let k_1k = (1000.0 * n_ir as f64 / fs as f64).round() as usize;
        let db_1k = db(spec[k_1k].norm());
        assert!(db_1k.abs() < 0.15, "Symmetrische linear_ir bei 1 kHz muss 0 dB sein, ist {db_1k:.3} dB");

        for h in &e.harmonische {
            assert!(h.energie_dbc < -50.0, "Identität darf keine H{} erzeugen: {:.1} dBc", h.ordnung, h.energie_dbc);
        }

        let lat = 73usize;
        let mut y = vec![0.0f32; x.len() + lat];
        y[lat..].copy_from_slice(&x);
        let e2 = entfalten(&y, fs, &plan, 3, 512);
        assert_eq!(e2.latenz_samples, lat as i64);
    }

    #[test]
    fn halbsample_fraktional_verzoegerung_verliert_keine_lineare_energie() {
        let fs = 48_000u32;
        let plan = FarinaPlan::standard(fs, 1.2, -6.0);
        let x = sweep_erzeugen(fs, &plan, 0);
        // 0,5-Sample-Fraktional-Verzögerung über gefensterten Sinc-Kern (33 Taps)
        let halb = 16i32;
        let mut kern = Vec::with_capacity((2 * halb + 1) as usize);
        for k in -halb..=halb {
            let t = k as f64 - 0.5;
            let sinc = (PI * t).sin() / (PI * t);
            let hann = 0.5 * (1.0 + (PI * k as f64 / (halb + 1) as f64).cos());
            kern.push(sinc * hann);
        }
        let mut y = vec![0.0f32; x.len()];
        for n in 0..x.len() {
            let mut acc = 0.0f64;
            for (idx, &w) in kern.iter().enumerate() {
                let src = n as isize - (idx as isize - halb as isize);
                if src >= 0 && (src as usize) < x.len() {
                    acc += x[src as usize] as f64 * w;
                }
            }
            // Dazu dieselbe Nichtlinearität wie beim unverzögerten Vergleich
            y[n] = (acc + 0.10 * acc * acc) as f32;
        }
        let y_int: Vec<f32> = x.iter().map(|&v| (v as f64 + 0.10 * (v as f64) * (v as f64)) as f32).collect();

        let e_int = entfalten(&y_int, fs, &plan, 3, 512);
        let e_frac = entfalten(&y, fs, &plan, 3, 512);
        let en_int: f64 = e_int.linear_ir.iter().map(|v| v * v).sum();
        let en_frac: f64 = e_frac.linear_ir.iter().map(|v| v * v).sum();
        let energie_diff_db = db_leistung(en_frac / en_int).abs();
        assert!(energie_diff_db < 0.3, "0,5-Sample-Verzögerung darf keine 3 dB lineare Energie verlieren: diff={energie_diff_db:.3} dB");

        let h2_int = e_int.harmonische.iter().find(|h| h.ordnung == 2).unwrap().energie_dbc;
        let h2_frac = e_frac.harmonische.iter().find(|h| h.ordnung == 2).unwrap().energie_dbc;
        assert!((h2_frac - h2_int).abs() < 0.5, "H2 dBc muss bei 0,5-Sample-Versatz stabil bleiben: int={h2_int:.2}, frac={h2_frac:.2}");
    }

    #[test]
    fn ungueltiger_plan_panickt_nicht() {
        let bad = FarinaPlan { vorlauf: 0, dauer: 0, f_start_hz: 1000.0, f_ende_hz: 500.0, amplitude: 0.5, blende: 0, nachlauf: 0 };
        assert!(sweep_erzeugen(48_000, &bad, 0).is_empty());
        assert!(invers_erzeugen(48_000, &bad).is_empty());
        let e = entfalten(&[0.0; 100], 48_000, &bad, 3, 64);
        assert!(e.linear_ir.is_empty());
    }
}
