//! Verfahren 15: Energy Decay Curve (EDC) & Nachhallzeit RT60 nach ISO 3382-1
//! (zeitumgekehrte Oktavband-Filterung, Lundeby-Abbruch/Rauschboden-Prüfung,
//! Schroeder-Rückwärtsintegration und T20/T30-Schätzung breitbandig und je Oktavband).
use super::rechts_abweichung;
use crate::aufnahme::Aufnahme;
use crate::ergebnis::{Edc, EdcBand, EdcKurve, EdcSchaetzung};
use crate::{DB_BODEN, db_leistung};
use std::f64::consts::PI;

/// Standard-Oktavband-Mittenfrequenzen für ISO 3382 (inkl. 125 Hz, 500 Hz, 1 kHz, 4 kHz, 8 kHz).
pub const OKTAV_BAENDER_HZ: [f64; 7] = [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0];

/// Höchstens so viele Stützpunkte werden in `daten.json` je EDC-Kurve gespeichert.
const MAX_KURVEN_PUNKTE: usize = 1024;
/// Minimales Bestimmtheitsmaß R² für gültige ISO-3382-Regression.
const MIN_R2: f64 = 0.90;
/// Maximal zulässiger Sprung unter `oben_db` am Beginn der Regression (verhindert Dry/Predelay-Bias).
const MAX_START_SPRUNG_DB: f64 = 3.0;
/// Mindestabstand (dB) des Rauschbodens/Fensterendes unter der unteren Regressionsgrenze (ISO 3382).
const MIN_ABKLING_RESERVE_DB: f64 = 10.0;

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

/// Zeitumgekehrte Oktavband-Filterung nach ISO 3382-1 (4.-Ordnung-Butterworth HP + LP):
/// Durch die Zeitumkehr liegt das Ausschwingen des Bandfilters vor `t = 0` (im Zero-Padding) und
/// verfälscht kurze Abklingzeiten oder reine Dirac-Impulse nicht.
fn oktavband_filtern_rueckwaerts(h: &[f64], fs: f64, fc: f64) -> Vec<f64> {
    let n = h.len();
    if n == 0 {
        return Vec::new();
    }
    let f_lo = fc / std::f64::consts::SQRT_2;
    let f_hi = fc * std::f64::consts::SQRT_2;
    const Q1: f64 = 0.541_196_100_146_197;
    const Q2: f64 = 1.306_562_964_876_376_6;
    let mut hp1 = Biquad::hochpass(fs, f_lo, Q1);
    let mut hp2 = Biquad::hochpass(fs, f_lo, Q2);
    let mut lp1 = Biquad::tiefpass(fs, f_hi, Q1);
    let mut lp2 = Biquad::tiefpass(fs, f_hi, Q2);

    // Zero-Padding vor dem Rückwärtslauf (= nach dem Ende von h) verhindert Einschwing-Artefakte
    let pad = ((fs / f_lo) * 6.0).round().clamp(64.0, 16_384.0) as usize;
    for _ in 0..pad {
        let v = hp2.prozess(hp1.prozess(0.0));
        let _ = lp2.prozess(lp1.prozess(v));
    }

    let mut aus = vec![0.0f64; n];
    for i in (0..n).rev() {
        let x = if h[i].is_finite() { h[i] } else { 0.0 };
        let v = hp2.prozess(hp1.prozess(x));
        aus[i] = lp2.prozess(lp1.prozess(v));
    }
    aus
}

/// Schätzt den Rauschboden (Leistung) aus den letzten 10 % der Impulsantwort sowie einen
/// Lundeby-Abbruchindex, falls ein echter Rauschboden erreicht wird.
/// Liefert `(abbruch_index, rauschboden_rel_db)`.
fn rauschboden_und_abbruch(h: &[f64], fs: f64) -> (usize, f64) {
    let n = h.len();
    if n < 16 {
        return (n, DB_BODEN);
    }
    // Kurzzeit-Leistung in 20-ms-Blöcken (mind. 8 Samples)
    let block = ((0.02 * fs).round() as usize).clamp(8, (n / 10).max(8));
    let bloecke = n / block;
    if bloecke < 5 {
        return (n, DB_BODEN);
    }
    let mut block_p = Vec::with_capacity(bloecke);
    let mut max_p = 0.0f64;
    for b in 0..bloecke {
        let s: f64 = h[b * block..(b + 1) * block]
            .iter()
            .map(|&v| if v.is_finite() { v * v } else { 0.0 })
            .sum::<f64>()
            / block as f64;
        if s > max_p {
            max_p = s;
        }
        block_p.push(s);
    }
    if max_p <= 0.0 {
        return (n, DB_BODEN);
    }
    // Rauschboden aus den letzten 10 % der Blöcke (mindestens 1 Block)
    let ende_n = (bloecke / 10).max(1);
    let p_ende: f64 = block_p[bloecke - ende_n..].iter().sum::<f64>() / ende_n as f64;
    let rausch_rel_db = if p_ende > 0.0 { db_leistung(p_ende / max_p) } else { DB_BODEN };

    // Falls am Ende noch ein messbarer Rauschboden vorliegt (> -110 dB), Schnittpunkt suchen,
    // ab dem die geglättete Hüllkurve dauerhaft im Rauschboden (+3 dB) liegt.
    if rausch_rel_db > -110.0 && rausch_rel_db < -15.0 {
        let schwelle = p_ende * 2.0; // +3 dB über Rauschboden
        // Prüfen, ob am Ende tatsächlich ein flaches Rauschplateau vorliegt (letzte 10 % ≈ vorletzte 10 %)
        let vor_start = bloecke.saturating_sub(2 * ende_n);
        let p_vor: f64 = block_p[vor_start..bloecke - ende_n].iter().sum::<f64>() / ende_n.max(1) as f64;
        let plateau = p_vor > 0.0 && (db_leistung(p_vor / p_ende)).abs() < 4.0;
        if plateau {
            // Ersten Block nach dem Maximum finden, der unter +3 dB über Rauschboden fällt
            let peak_b = block_p.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map(|(i, _)| i).unwrap_or(0);
            if let Some(rel) = block_p[peak_b..].iter().position(|&p| p <= schwelle) {
                let abbruch = ((peak_b + rel + 1) * block).min(n).max(block * 2);
                return (abbruch, rausch_rel_db);
            }
        }
    }
    (n, rausch_rel_db)
}

/// Schroeder-Rückwärtsintegration einer Impulsantwort `h`:
/// `EDC[n] = 10 · log10( (Σ_{k=n}^{N-1} h[k]²) / (Σ_{k=0}^{N-1} h[k]²) )`.
/// Nicht-endliche Samples werden sicher als `0.0` behandelt.
pub fn schroeder_edc_db(h: &[f64]) -> Vec<f64> {
    let n = h.len();
    if n == 0 {
        return Vec::new();
    }
    let mut rueck = vec![0.0f64; n];
    let mut akku = 0.0f64;
    for i in (0..n).rev() {
        let v = if h[i].is_finite() { h[i] } else { 0.0 };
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
/// Gibt `None` zurück, wenn:
/// * `edc_db[i0]` schon tiefer als `oben_db - 3 dB` startet (Dry-/Predelay-Sprung),
/// * der Rauschboden / das Fensterende nicht mind. 10 dB unter `unten_db` liegt,
/// * `R² < 0,90` ist, oder
/// * das ISO-3382-Filterkriterium `B · T60 >= 4` (falls `bandbreite_hz` angegeben) verletzt ist.
fn regression_rt60(edc_db: &[f64], fs: f64, oben_db: f64, unten_db: f64, rausch_rel_db: f64, bandbreite_hz: Option<f64>) -> (Option<f64>, Option<f64>) {
    // Rauschboden / Abkling-Reserve: am Ende muss der Pegel mindestens 10 dB unter `unten_db` liegen
    if rausch_rel_db > unten_db - MIN_ABKLING_RESERVE_DB {
        return (None, None);
    }
    let Some(i0) = edc_db.iter().position(|&v| v <= oben_db) else { return (None, None) };
    // Dry/Predelay-Sprung: wenn das erste Sample <= oben_db bereits tiefer als oben_db − 3 dB liegt,
    // fehlt der obere Teil des Regressionsbereichs (z. B. 70 % Direktschall-Anteil).
    if edc_db[i0] < oben_db - MAX_START_SPRUNG_DB {
        return (None, None);
    }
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
    if r2 < MIN_R2 {
        return (None, None);
    }
    // ISO 3382-1 Filterkriterium: B · T60 >= 4 (Vermeidung von Filter-Eigenzeit als Schein-RT60)
    if let Some(b_hz) = bandbreite_hz
        && b_hz * rt60 < 4.0
    {
        return (None, None);
    }
    (Some(rt60), Some(r2))
}

fn schaetzen(h: &[f64], fs: f64, bandbreite_hz: Option<f64>) -> (Vec<f64>, EdcSchaetzung) {
    let (abbruch, rausch_rel_db) = rauschboden_und_abbruch(h, fs);
    let mut edc_db = schroeder_edc_db(&h[..abbruch]);
    // Für die Plot-Darstellung volle Länge mit DB_BODEN hinter dem Abbruch auffüllen
    let end_pegel_db = rausch_rel_db;
    let (edt_s, _) = regression_rt60(&edc_db, fs, -0.001, -10.0, rausch_rel_db, bandbreite_hz);
    let (t20_s, t20_r2) = regression_rt60(&edc_db, fs, -5.0, -25.0, rausch_rel_db, bandbreite_hz);
    let (t30_s, t30_r2) = regression_rt60(&edc_db, fs, -5.0, -35.0, rausch_rel_db, bandbreite_hz);
    if edc_db.len() < h.len() {
        edc_db.resize(h.len(), DB_BODEN);
    }
    (edc_db, EdcSchaetzung { edt_s, t20_s, t20_r2, t30_s, t30_r2, end_pegel_db })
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
    let spitze = h.iter().fold(0.0f64, |m, &v| if v.is_finite() { m.max(v.abs()) } else { m });
    let einsatz = if spitze > 0.0 {
        let schwelle = 0.1 * spitze;
        h.iter().position(|&v| v.is_finite() && v.abs() >= schwelle).unwrap_or(0)
    } else {
        0
    };
    let h_ab = &h[einsatz..];
    let (breit_edc, breit) = schaetzen(h_ab, fs, None);
    let kurve = ausduennen(&breit_edc, fs);

    let mut baender = Vec::new();
    for &fc in &OKTAV_BAENDER_HZ {
        if fc * std::f64::consts::SQRT_2 >= 0.48 * fs {
            continue;
        }
        let bandbreite = fc * std::f64::consts::FRAC_1_SQRT_2; // fc * (√2 − 1/√2)
        let gefiltert = oktavband_filtern_rueckwaerts(h_ab, fs, fc);
        let (b_edc, schaetzung) = schaetzen(&gefiltert, fs, Some(bandbreite));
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
        let soll_rt60 = 1.5f64;
        let tau = soll_rt60 / (3.0 * 10.0f64.ln());
        let n = 3 * fs as usize;
        let mut rng = Zufall(42);
        let h: Vec<f64> = (0..n).map(|i| rng.gleich() * (-(i as f64 / fs as f64) / tau).exp()).collect();
        let e = aus_impulsantwort(&h, fs, 0, DB_BODEN);
        let t20 = e.breit.t20_s.expect("T20 breitbandig muss vorliegen");
        let t30 = e.breit.t30_s.expect("T30 breitbandig muss vorliegen");
        assert!((t20 - soll_rt60).abs() / soll_rt60 < 0.03, "T20 = {t20:.4} s vs Soll {soll_rt60:.4} s");
        assert!((t30 - soll_rt60).abs() / soll_rt60 < 0.03, "T30 = {t30:.4} s vs Soll {soll_rt60:.4} s");
        assert!(e.breit.t30_r2.unwrap() > 0.99);

        for &fc in &[125.0, 500.0, 1000.0, 4000.0, 8000.0] {
            let b = e.baender.iter().find(|b| (b.mitte_hz - fc).abs() < 1.0).unwrap_or_else(|| panic!("Band {fc} Hz fehlt"));
            let bt30 = b.schaetzung.t30_s.unwrap_or_else(|| panic!("Band {fc} Hz ohne T30"));
            assert!((bt30 - soll_rt60).abs() / soll_rt60 < 0.12, "Band {fc} Hz: T30 = {bt30:.3} s vs {soll_rt60:.3} s");
        }
    }

    #[test]
    fn reiner_dirac_impuls_ergibt_auch_in_oktavbaendern_keine_schein_nachhallzeit() {
        let mut h = vec![0.0f64; 48_000];
        h[0] = 1.0;
        let e = aus_impulsantwort(&h, 48_000, 0, DB_BODEN);
        assert!(e.breit.t20_s.is_none());
        assert!(e.breit.t30_s.is_none());
        for b in &e.baender {
            assert!(
                b.schaetzung.t20_s.is_none() && b.schaetzung.t30_s.is_none(),
                "Band {} Hz darf bei reinem Dirac keine Schein-RT60 liefern: {:?}",
                b.mitte_hz,
                b.schaetzung
            );
        }
        assert!(e.kurve.pegel_db.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn dry_sprung_und_zu_kurzes_fenster_liefern_none_statt_bias() {
        let fs = 48_000u32;
        let soll_rt60 = 1.5f64;
        let tau = soll_rt60 / (3.0 * 10.0f64.ln());
        let mut rng = Zufall(7);
        // 1) Abgeschnittenes Fenster (0,4 s bei 1,5 s RT60 -> fällt nur ~16 dB ab)
        let kurz: Vec<f64> = (0..(0.4 * fs as f64) as usize).map(|i| rng.gleich() * (-(i as f64 / fs as f64) / tau).exp()).collect();
        let e_kurz = aus_impulsantwort(&kurz, fs, 0, DB_BODEN);
        assert!(e_kurz.breit.t20_s.is_none(), "Abgeschnittene IR darf kein T20 liefern: {:?}", e_kurz.breit);
        assert!(e_kurz.breit.t30_s.is_none(), "Abgeschnittene IR darf kein T30 liefern: {:?}", e_kurz.breit);

        // 2) Dominanter Direktschall-Spike (EDC springt bei n=1 sofort unter -12 dB)
        let mut dry_wet: Vec<f64> = (0..3 * fs as usize).map(|i| 0.05 * rng.gleich() * (-(i as f64 / fs as f64) / tau).exp()).collect();
        dry_wet[0] = 20.0;
        let e_dry = aus_impulsantwort(&dry_wet, fs, 0, DB_BODEN);
        assert!(e_dry.breit.t20_s.is_none(), "Dry-Sprung unter −8 dB darf kein verzerrtes T20 liefern: {:?}", e_dry.breit);

        // 3) Nicht-endliche Samples in schroeder_edc_db crashen oder vergiften nicht
        let edc_nan = schroeder_edc_db(&[1.0, f64::NAN, 0.5, f64::INFINITY, 0.25]);
        assert!(edc_nan.iter().all(|v| v.is_finite()));
    }
}
