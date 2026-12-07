//! Verfahren 15: Energy Decay Curve (EDC) & Nachhallzeit RT60 nach ISO 3382-1
//! (Schroeder-Rückwärtsintegration, T20/T30-Schätzung breitbandig und je Oktavband).
use super::rechts_abweichung;
use crate::aufnahme::Aufnahme;
use crate::ergebnis::{Edc, EdcBand, EdcKurve, EdcSchaetzung};
use crate::{DB_BODEN, db_leistung};
use std::f64::consts::PI;

/// Standard-Oktavband-Mittenfrequenzen für ISO 3382 (inkl. 125 Hz, 500 Hz, 1 kHz, 4 kHz, 8 kHz).
pub const OKTAV_BAENDER_HZ: [f64; 7] = [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0];

/// Höchstens so viele Stützpunkte werden in `daten.json` je EDC-Kurve gespeichert.
const MAX_KURVEN_PUNKTE: usize = 1024;

#[derive(Clone, Debug)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn tiefpass(fs: f64, fc: f64, q: f64) -> Self {
        let w0 = 2.0 * PI * (fc / fs).clamp(1e-5, 0.49);
        let c = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self { b0: (1.0 - c) * 0.5 / a0, b1: (1.0 - c) / a0, b2: (1.0 - c) * 0.5 / a0, a1: -2.0 * c / a0, a2: (1.0 - alpha) / a0, z1: 0.0, z2: 0.0 }
    }

    fn hochpass(fs: f64, fc: f64, q: f64) -> Self {
        let w0 = 2.0 * PI * (fc / fs).clamp(1e-5, 0.49);
        let c = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self { b0: (1.0 + c) * 0.5 / a0, b1: -(1.0 + c) / a0, b2: (1.0 + c) * 0.5 / a0, a1: -2.0 * c / a0, a2: (1.0 - alpha) / a0, z1: 0.0, z2: 0.0 }
    }

    #[inline]
    fn prozess(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Filtert eine Impulsantwort auf ein Oktavband (`fc / √2` bis `fc · √2`) mittels
/// 4.-Ordnung-Butterworth-Hochpass + 4.-Ordnung-Butterworth-Tiefpass in 64 Bit.
fn oktavband_filtern(h: &[f64], fs: f64, fc: f64) -> Vec<f64> {
    let f_lo = fc / std::f64::consts::SQRT_2;
    let f_hi = fc * std::f64::consts::SQRT_2;
    const Q1: f64 = 0.541_196_100_146_197;
    const Q2: f64 = 1.306_562_964_876_376_6;
    let mut hp1 = Biquad::hochpass(fs, f_lo, Q1);
    let mut hp2 = Biquad::hochpass(fs, f_lo, Q2);
    let mut lp1 = Biquad::tiefpass(fs, f_hi, Q1);
    let mut lp2 = Biquad::tiefpass(fs, f_hi, Q2);
    h.iter()
        .map(|&x| {
            let v = hp2.prozess(hp1.prozess(x));
            lp2.prozess(lp1.prozess(v))
        })
        .collect()
}

/// Schroeder-Rückwärtsintegration einer Impulsantwort `h`:
/// `EDC[n] = 10 · log10( (Σ_{k=n}^{N-1} h[k]²) / (Σ_{k=0}^{N-1} h[k]²) )`.
pub fn schroeder_edc_db(h: &[f64]) -> Vec<f64> {
    let n = h.len();
    if n == 0 {
        return Vec::new();
    }
    let mut rueck = vec![0.0f64; n];
    let mut akku = 0.0f64;
    for i in (0..n).rev() {
        let v = h[i];
        akku += v * v;
        rueck[i] = akku;
    }
    let gesamt = rueck[0];
    if gesamt <= 0.0 {
        return vec![DB_BODEN; n];
    }
    rueck.into_iter().map(|e| if e > 0.0 { db_leistung(e / gesamt).min(0.0) } else { DB_BODEN }).collect()
}

/// Lineare Regression auf `edc_db` im Bereich `[oben_db, unten_db]` (z. B. −5 bis −25 dB für T20).
/// Liefert `(RT60_s, R²)`.
fn regression_rt60(edc_db: &[f64], fs: f64, oben_db: f64, unten_db: f64) -> (Option<f64>, Option<f64>) {
    let Some(i0) = edc_db.iter().position(|&v| v <= oben_db) else { return (None, None) };
    let Some(i1) = edc_db[i0..].iter().position(|&v| v <= unten_db).map(|off| i0 + off) else {
        return (None, None);
    };
    let anzahl = i1 - i0 + 1;
    if anzahl < 4 {
        return (None, None);
    }
    let nf = anzahl as f64;
    let (mut sx, mut sy) = (0.0f64, 0.0f64);
    for (k, &y) in edc_db[i0..=i1].iter().enumerate() {
        let t = (i0 + k) as f64 / fs;
        sx += t;
        sy += y;
    }
    let mx = sx / nf;
    let my = sy / nf;
    let (mut sxx, mut sxy, mut syy) = (0.0f64, 0.0f64, 0.0f64);
    for (k, &y) in edc_db[i0..=i1].iter().enumerate() {
        let dx = (i0 + k) as f64 / fs - mx;
        let dy = y - my;
        sxx += dx * dx;
        sxy += dx * dy;
        syy += dy * dy;
    }
    if sxx <= 0.0 {
        return (None, None);
    }
    let steigung = sxy / sxx; // dB pro Sekunde (negativ)
    if steigung >= -1e-6 {
        return (None, None);
    }
    let rt60 = -60.0 / steigung;
    let r2 = if syy > 0.0 { ((sxy * sxy) / (sxx * syy)).clamp(0.0, 1.0) } else { 1.0 };
    (Some(rt60), Some(r2))
}

fn schaetzen(edc_db: &[f64], fs: f64) -> EdcSchaetzung {
    let (edt_s, _) = regression_rt60(edc_db, fs, -0.001, -10.0);
    let (t20_s, t20_r2) = regression_rt60(edc_db, fs, -5.0, -25.0);
    let (t30_s, t30_r2) = regression_rt60(edc_db, fs, -5.0, -35.0);
    let end_pegel_db = edc_db.last().copied().unwrap_or(DB_BODEN);
    EdcSchaetzung { edt_s, t20_s, t20_r2, t30_s, t30_r2, end_pegel_db }
}

fn ausduennen(edc_db: &[f64], fs: f64) -> EdcKurve {
    let n = edc_db.len();
    if n == 0 {
        return EdcKurve::default();
    }
    let schritt = n.div_ceil(MAX_KURVEN_PUNKTE).max(1);
    let mut zeit_s = Vec::with_capacity(n.div_ceil(schritt) + 1);
    let mut pegel_db = Vec::with_capacity(n.div_ceil(schritt) + 1);
    let mut i = 0usize;
    while i < n {
        zeit_s.push(i as f64 / fs);
        pegel_db.push(edc_db[i]);
        if i + schritt >= n && i != n - 1 {
            i = n - 1;
        } else {
            i += schritt;
        }
    }
    EdcKurve { zeit_s, pegel_db }
}

/// Berechnet EDC und RT60 (T20/T30 breitbandig + Oktavbänder) direkt aus einer Impulsantwort `h`.
pub fn aus_impulsantwort(h: &[f64], abtastrate: u32, latenz_bezug: u32, rechts_abweichung_dbfs: f64) -> Edc {
    let fs = abtastrate.max(1) as f64;
    // Einsatzpunkt (Direktschall-Ankunft): erste Stelle >= -20 dB der Spitze
    let spitze = h.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let einsatz = if spitze > 0.0 {
        let schwelle = 0.1 * spitze;
        h.iter().position(|v| v.abs() >= schwelle).unwrap_or(0)
    } else {
        0
    };
    let h_ab = &h[einsatz..];
    let breit_edc = schroeder_edc_db(h_ab);
    let breit = schaetzen(&breit_edc, fs);
    let kurve = ausduennen(&breit_edc, fs);

    let mut baender = Vec::new();
    for &fc in &OKTAV_BAENDER_HZ {
        if fc * std::f64::consts::SQRT_2 >= 0.48 * fs {
            continue;
        }
        let gefiltert = oktavband_filtern(h_ab, fs, fc);
        let b_edc = schroeder_edc_db(&gefiltert);
        let schaetzung = schaetzen(&b_edc, fs);
        let b_kurve = ausduennen(&b_edc, fs);
        baender.push(EdcBand { mitte_hz: fc, schaetzung, kurve: b_kurve });
    }

    Edc {
        abtastrate,
        latenz_bezug,
        einsatz_samples: einsatz as u32,
        dauer_s: h_ab.len() as f64 / fs,
        breit,
        kurve,
        baender,
        rechts_abweichung_dbfs,
    }
}

pub(super) fn auswerten(aufnahme: &Aufnahme, vorlauf: usize, hoehe: f64, laenge: usize) -> Edc {
    let fall = &aufnahme.fall;
    let latenz = fall.latenz_gemeldet as usize;
    let start = (vorlauf + latenz).min(aufnahme.antwort.l.len());
    let ende = (start + laenge).min(aufnahme.antwort.l.len());
    let h: Vec<f64> = aufnahme.antwort.l[start..ende].iter().map(|v| *v as f64 / hoehe).collect();
    aus_impulsantwort(&h, fall.abtastrate, fall.latenz_gemeldet, rechts_abweichung(&aufnahme.antwort))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programm::Zufall;

    #[test]
    fn schaetzt_rt60_an_synthetischem_exponentiellem_zerfall_genau() {
        let fs = 48_000u32;
        let soll_rt60 = 1.5f64; // Sekunden
        let tau = soll_rt60 / (3.0 * 10.0f64.ln());
        // Fenster 3,0 s (> 1,5 * RT60, sodass am Ende < −120 dB)
        let n = 3 * fs as usize;
        // deterministisches Rauschen × e^(-t/tau), damit alle Oktavbänder Energie tragen
        let mut rng = Zufall(42);
        let h: Vec<f64> = (0..n)
            .map(|i| {
                let t = i as f64 / fs as f64;
                rng.gleich() * (-t / tau).exp()
            })
            .collect();
        let e = aus_impulsantwort(&h, fs, 0, DB_BODEN);
        let t20 = e.breit.t20_s.expect("T20 breitbandig muss vorliegen");
        let t30 = e.breit.t30_s.expect("T30 breitbandig muss vorliegen");
        assert!((t20 - soll_rt60).abs() / soll_rt60 < 0.03, "T20 = {t20:.4} s vs Soll {soll_rt60:.4} s");
        assert!((t30 - soll_rt60).abs() / soll_rt60 < 0.03, "T30 = {t30:.4} s vs Soll {soll_rt60:.4} s");
        assert!(e.breit.t30_r2.unwrap() > 0.99, "R² muss nahe 1 liegen");

        // Oktavbänder (125, 500, 1k, 4k, 8k alle enthalten und nahe 1,5 s)
        for &fc in &[125.0, 500.0, 1000.0, 4000.0, 8000.0] {
            let b = e.baender.iter().find(|b| (b.mitte_hz - fc).abs() < 1.0).unwrap_or_else(|| panic!("Band {fc} Hz fehlt"));
            let bt30 = b.schaetzung.t30_s.unwrap_or_else(|| panic!("Band {fc} Hz ohne T30"));
            assert!((bt30 - soll_rt60).abs() / soll_rt60 < 0.12, "Band {fc} Hz: T30 = {bt30:.3} s vs {soll_rt60:.3} s");
        }
    }

    #[test]
    fn reiner_einzelimpuls_ergibt_keine_nans() {
        let mut h = vec![0.0f64; 48_000];
        h[0] = 1.0;
        let e = aus_impulsantwort(&h, 48_000, 0, DB_BODEN);
        assert!(e.breit.t20_s.is_none());
        assert!(e.breit.t30_s.is_none());
        assert!(e.kurve.pegel_db.iter().all(|v| v.is_finite()));
    }
}
