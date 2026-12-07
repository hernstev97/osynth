//! Automatisierte Parameterfahrten („Knob-Sweeps“) und Zipper-Noise-Erkennung.
//!
//! Fährt einen Parameter des Kandidaten Block für Block stetig über seinen Bereich, während ein
//! zur Abtastrate und zu Zweierpotenz-Blockgrößen teilerfremder Dauerton (`237,7 Hz`) anliegt,
//! und trennt echte Blockgrenzen-Klicks (Zipper-Noise) von glatten Obertönen nichtlinearer Geräte:
//! 1. **Hochpass-Residuum** (4.-Ordnung-Butterworth oberhalb von `min(3 kHz, 0,20·fs)`) während
//!    der Rampe im Vergleich zum Maximum der eingeschwungenen Basislinien vor **und** nach der
//!    Rampe (erkennt auch tiefpass- oder oversampling-gefilterte Parametersprünge).
//! 2. **Phasen-gebündelte 3. Differenz** (`d3[n] = (y[n] − 3y[n−1] + 3y[n−2] − y[n−3]) / 2`,
//!    stufen-kalibriert: Einheitssprung = 0 dBFS), gruppiert nach `n mod Blockgröße` (latenz-invariant).
//! 3. **Getrennte Auswertung beider Kanäle (L und R):** Ein Fehler auf Kanal R wird niemals
//!    durch Kanal L maskiert.
use crate::aufnahme::Stereo;
use crate::kandidat::Kandidat;
use crate::{DB_BODEN, db};
use std::f64::consts::PI;

/// Einstellungen für eine automatisierte Parameterfahrt.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct KnobSweepPlan {
    pub param_id: u32,
    pub param_name: String,
    /// Startwert der Rampe (normiert 0…1)
    pub von_normiert: f64,
    /// Endwert der Rampe (normiert 0…1)
    pub bis_normiert: f64,
    /// Frequenz des Trägertons in Hz (Vorgabe 237,7 Hz – teilerfremd zu 44,1/48/96 kHz und 2^k-Blöcken)
    pub ton_hz: f64,
    /// Pegel des Trägertons in dBFS (Vorgabe −12 dBFS)
    pub pegel_dbfs: f64,
    /// Eingeschwungener Vorlauf vor der Rampe in Sekunden
    pub vorlauf_s: f64,
    /// Dauer der kontinuierlichen Rampe in Sekunden (Vorgabe 0,25 s für deutliche Stufenauflösung)
    pub rampe_s: f64,
    /// Eingeschwungener Nachlauf nach der Rampe in Sekunden
    pub nachlauf_s: f64,
}

impl KnobSweepPlan {
    pub fn standard(param_id: u32, param_name: impl Into<String>, von_normiert: f64, bis_normiert: f64) -> Self {
        Self {
            param_id,
            param_name: param_name.into(),
            von_normiert: von_normiert.clamp(0.0, 1.0),
            bis_normiert: bis_normiert.clamp(0.0, 1.0),
            ton_hz: 237.7,
            pegel_dbfs: -12.0,
            vorlauf_s: 0.15,
            rampe_s: 0.25,
            nachlauf_s: 0.15,
        }
    }
}

/// Messwerte eines einzelnen Audiokanals (L oder R) während der Parameterfahrt.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ZipperKanal {
    pub hochpass_rest_rms_dbfs: f64,
    pub hochpass_rest_spitze_dbfs: f64,
    /// Maximum aus eingeschwungenem Vorlauf und eingeschwungenem Nachlauf (dBFS)
    pub hochpass_basis_rms_dbfs: f64,
    /// Überhöhung des Hochpass-Residuums während der Rampe über die eingeschwungene Basislinie (dB)
    pub hochpass_ueberhoehung_db: f64,
    pub block_grenz_rms_dbfs: f64,
    pub block_innen_rms_dbfs: f64,
    pub block_grenz_spitze_dbfs: f64,
    pub block_grenz_ueberhoehung_db: f64,
}

impl ZipperKanal {
    /// Prüft diesen Kanal unabhängig gegen beide Kriterien (3.-Differenz-Blockgrenze und Hochpass-Residuum).
    pub fn bestanden(&self, grenze_dbfs: f64, ueberhoehung_grenze_db: f64) -> bool {
        let d3_verstoss = self.block_grenz_spitze_dbfs > grenze_dbfs && self.block_grenz_ueberhoehung_db > ueberhoehung_grenze_db;
        let hp_verstoss = self.hochpass_rest_spitze_dbfs > grenze_dbfs && self.hochpass_ueberhoehung_db > ueberhoehung_grenze_db;
        !(d3_verstoss || hp_verstoss)
    }
}

/// Auswertung einer Parameterfahrt hinsichtlich Zipper-Noise (beide Kanäle getrennt geprüft).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ZipperErgebnis {
    pub param_id: u32,
    pub param_name: String,
    pub von_normiert: f64,
    pub bis_normiert: f64,
    pub abtastrate: u32,
    pub blockgroesse: usize,
    /// Schlechtester Wert über L/R: RMS des Hochpass-Residuums während der Rampe (dBFS)
    pub hochpass_rest_rms_dbfs: f64,
    /// Schlechtester Wert über L/R: Spitze des Hochpass-Residuums während der Rampe (dBFS)
    pub hochpass_rest_spitze_dbfs: f64,
    /// Maximum der eingeschwungenen Basislinien (Vor- und Nachlauf, dBFS)
    pub hochpass_basis_rms_dbfs: f64,
    /// Schlechteste Hochpass-Überhöhung über der eingeschwungenen Basislinie (dB)
    pub hochpass_ueberhoehung_db: f64,
    /// Größter Phasen-RMS der 3. Differenz über L/R (dBFS)
    pub block_grenz_rms_dbfs: f64,
    /// Median-Phasen-RMS der 3. Differenz (Hintergrund innerhalb der Blöcke, dBFS)
    pub block_innen_rms_dbfs: f64,
    /// Größte Spitze der 3. Differenz auf der lautesten Block-Phase über L/R (dBFS)
    pub block_grenz_spitze_dbfs: f64,
    /// Größte Blockphasen-Überhöhung über L/R (dB)
    pub block_grenz_ueberhoehung_db: f64,
    /// Einzelwerte links und rechts (verhindern Kanal-Maskierung)
    pub links: ZipperKanal,
    pub rechts: ZipperKanal,
    /// Anzahl nicht-endlicher Samples während der Fahrt
    pub nan_oder_inf: usize,
}

impl ZipperErgebnis {
    /// Besteht nur, wenn keine `NaN`/`Inf` auftreten **und** sowohl Kanal L als auch Kanal R
    /// sowohl die Blockgrenzen- als auch die Hochpass-Residuum-Prüfung bestehen.
    pub fn bestanden(&self, grenze_dbfs: f64, ueberhoehung_grenze_db: f64) -> bool {
        self.nan_oder_inf == 0
            && self.links.bestanden(grenze_dbfs, ueberhoehung_grenze_db)
            && self.rechts.bestanden(grenze_dbfs, ueberhoehung_grenze_db)
    }

    /// Höchster gemessener Klick-Pegel (Maximum aus Blockgrenz-Spitze und Hochpass-Spitze über L/R).
    pub fn klick_spitze_dbfs(&self) -> f64 {
        self.block_grenz_spitze_dbfs.max(self.hochpass_rest_spitze_dbfs)
    }

    /// Höchste gemessene Überhöhung (Maximum aus Blockphasen- und Hochpass-Überhöhung über L/R).
    pub fn max_ueberhoehung_db(&self) -> f64 {
        self.block_grenz_ueberhoehung_db.max(self.hochpass_ueberhoehung_db)
    }
}

/// 2.-Ordnung-Butterworth-Biquad (Hochpass) in 64 Bit.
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
    fn hochpass(fs: f64, fc: f64, q: f64) -> Self {
        let w0 = 2.0 * PI * (fc / fs).clamp(1e-4, 0.49);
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

/// Führt eine automatisierte Parameterfahrt Block für Block über einen laufenden Kandidaten aus.
pub fn messen(kandidat: &mut dyn Kandidat, plan: &KnobSweepPlan) -> Result<(ZipperErgebnis, Stereo), String> {
    let fs = kandidat.abtastrate();
    let block = kandidat.blockgroesse().max(1);
    if fs == 0 {
        return Err("Zipper-Messung: Abtastrate 0".into());
    }

    kandidat.parameter_setzen(plan.param_id, plan.von_normiert)?;
    kandidat.neu_starten()?;
    let latenz = kandidat.latenz() as usize;

    let bloecke_fuer = |s: f64| ((s * fs as f64 / block as f64).round() as usize).max(4);
    let vor_bloecke = bloecke_fuer(plan.vorlauf_s);
    let ramp_bloecke = bloecke_fuer(plan.rampe_s).max(16);
    let nach_bloecke = bloecke_fuer(plan.nachlauf_s) + latenz.div_ceil(block);
    let gesamt_bloecke = vor_bloecke + ramp_bloecke + nach_bloecke;
    let gesamt_samples = gesamt_bloecke * block;

    let amp = 10f64.powf(plan.pegel_dbfs / 20.0);
    let blende = (fs as usize / 200).max(16).min(vor_bloecke * block / 3);

    let mut aus_l = Vec::with_capacity(gesamt_samples);
    let mut aus_r = Vec::with_capacity(gesamt_samples);
    let mut ein_block_l = vec![0.0f32; block];

    for blk in 0..gesamt_bloecke {
        if blk >= vor_bloecke && blk < vor_bloecke + ramp_bloecke {
            let t = (blk - vor_bloecke + 1) as f64 / ramp_bloecke as f64;
            let wert = (plan.von_normiert + (plan.bis_normiert - plan.von_normiert) * t).clamp(0.0, 1.0);
            kandidat.parameter_setzen(plan.param_id, wert)?;
        }
        let start = blk * block;
        for (i, platz) in ein_block_l.iter_mut().enumerate().take(block) {
            let n = start + i;
            let mut s = amp * (2.0 * PI * plan.ton_hz * n as f64 / fs as f64).sin();
            if n < blende {
                s *= 0.5 * (1.0 - (PI * n as f64 / blende as f64).cos());
            }
            *platz = s as f32;
        }
        let ein = Stereo { l: ein_block_l.clone(), r: ein_block_l.clone() };
        let teil = kandidat.rechnen(&ein)?;
        if teil.l.len() != block || teil.r.len() != block {
            return Err(format!("Zipper-Messung: Antwortblock hat {}/{} Samples statt {block}", teil.l.len(), teil.r.len()));
        }
        aus_l.extend_from_slice(&teil.l);
        aus_r.extend_from_slice(&teil.r);
    }

    let rampe_start = vor_bloecke * block + latenz;
    let rampe_ende = ((vor_bloecke + ramp_bloecke) * block + latenz).min(aus_l.len());
    let ergebnis = auswerten(&aus_l, &aus_r, fs, block, plan, rampe_start, rampe_ende);
    Ok((ergebnis, Stereo { l: aus_l, r: aus_r }))
}

/// Wertet ein bereits aufgenommenes Knob-Sweep-Signal (L/R) auf Zipper-Noise aus.
pub fn auswerten(l: &[f32], r: &[f32], abtastrate: u32, blockgroesse: usize, plan: &KnobSweepPlan, rampe_start: usize, rampe_ende: usize) -> ZipperErgebnis {
    let nan_oder_inf = l.iter().chain(r.iter()).filter(|v| !v.is_finite()).count();
    let links = auswerten_kanal(l, abtastrate, blockgroesse, rampe_start, rampe_ende);
    let rechts = auswerten_kanal(r, abtastrate, blockgroesse, rampe_start, rampe_ende);
    ZipperErgebnis {
        param_id: plan.param_id,
        param_name: plan.param_name.clone(),
        von_normiert: plan.von_normiert,
        bis_normiert: plan.bis_normiert,
        abtastrate,
        blockgroesse,
        hochpass_rest_rms_dbfs: links.hochpass_rest_rms_dbfs.max(rechts.hochpass_rest_rms_dbfs),
        hochpass_rest_spitze_dbfs: links.hochpass_rest_spitze_dbfs.max(rechts.hochpass_rest_spitze_dbfs),
        hochpass_basis_rms_dbfs: links.hochpass_basis_rms_dbfs.max(rechts.hochpass_basis_rms_dbfs),
        hochpass_ueberhoehung_db: links.hochpass_ueberhoehung_db.max(rechts.hochpass_ueberhoehung_db),
        block_grenz_rms_dbfs: links.block_grenz_rms_dbfs.max(rechts.block_grenz_rms_dbfs),
        block_innen_rms_dbfs: links.block_innen_rms_dbfs.max(rechts.block_innen_rms_dbfs),
        block_grenz_spitze_dbfs: links.block_grenz_spitze_dbfs.max(rechts.block_grenz_spitze_dbfs),
        block_grenz_ueberhoehung_db: links.block_grenz_ueberhoehung_db.max(rechts.block_grenz_ueberhoehung_db),
        links,
        rechts,
        nan_oder_inf,
    }
}

fn auswerten_kanal(y: &[f32], abtastrate: u32, blockgroesse: usize, rampe_start: usize, rampe_ende: usize) -> ZipperKanal {
    let n = y.len();
    let b = blockgroesse.max(4);
    let fs = abtastrate.max(1) as f64;
    // 3 kHz (bzw. 0,2·fs) fängt auch tiefpass- oder oversampling-gefilterte Parametersprünge (3–8 kHz)
    let fc = (3000.0f64).min(0.20 * fs);
    let mut hp1 = Biquad::hochpass(fs, fc, 0.541_196_100_146_197);
    let mut hp2 = Biquad::hochpass(fs, fc, 1.306_562_964_876_376_6);

    let mut hp = vec![0.0f64; n];
    for (i, &v) in y.iter().enumerate() {
        let s = if v.is_finite() { v as f64 } else { 0.0 };
        hp[i] = hp2.prozess(hp1.prozess(s));
    }

    let rms_bereich = |von: usize, bis: usize| -> f64 {
        let a = von.min(n);
        let e = bis.min(n);
        if e <= a {
            return 0.0;
        }
        let q: f64 = hp[a..e].iter().map(|v| v * v).sum();
        (q / (e - a) as f64).sqrt()
    };

    // Eingeschwungene Basislinie = Maximum aus Vorlauf (bei `von_normiert`) und Nachlauf (bei `bis_normiert`)
    // Dadurch erzeugen stetig steigende reguläre Sättigungs-Obertöne niemals Fehlalarme.
    let basis_vor = rms_bereich(rampe_start / 2, rampe_start.saturating_sub(b));
    let nach_start = (rampe_ende + (n.saturating_sub(rampe_ende)) / 3).max(rampe_ende + 2 * b);
    let basis_nach = rms_bereich(nach_start, n.saturating_sub(b));
    let basis_rms = basis_vor.max(basis_nach);

    // Rampe ohne den allerersten und allerletzten Block (Übergang in/aus Rampe)
    let r_von = (rampe_start + b).min(n);
    let r_bis = rampe_ende.saturating_sub(b).max(r_von).min(n);
    let (mut hp_q, mut hp_max) = (0.0f64, 0.0f64);
    for &v in &hp[r_von..r_bis] {
        hp_q += v * v;
        hp_max = hp_max.max(v.abs());
    }
    let hp_rms = if r_bis > r_von { (hp_q / (r_bis - r_von) as f64).sqrt() } else { 0.0 };
    let hp_rms_db = if hp_rms > 0.0 { db(hp_rms) } else { DB_BODEN };
    let hp_max_db = if hp_max > 0.0 { db(hp_max) } else { DB_BODEN };
    let hp_basis_db = if basis_rms > 0.0 { db(basis_rms) } else { DB_BODEN };
    let hp_ueberh = if hp_rms > 0.0 && basis_rms > 0.0 {
        (hp_rms_db - hp_basis_db).max(0.0)
    } else if hp_rms > 0.0 {
        60.0
    } else {
        0.0
    };

    // Phasen-gebündelte 3. Differenz d3[i] = (y[i] - 3y[i-1] + 3y[i-2] - y[i-3]) / 2
    // (exakte Stufen-Kalibrierung: eine Einheitssprung-Stufe 0→1 ergibt Spitze 1,0 = 0 dBFS)
    let mut sum_q = vec![0.0f64; b];
    let mut max_p = vec![0.0f64; b];
    let mut cnt = vec![0usize; b];
    let start_d3 = r_von.max(3);
    for i in start_d3..r_bis {
        let s0 = if y[i].is_finite() { y[i] as f64 } else { 0.0 };
        let s1 = if y[i - 1].is_finite() { y[i - 1] as f64 } else { 0.0 };
        let s2 = if y[i - 2].is_finite() { y[i - 2] as f64 } else { 0.0 };
        let s3 = if y[i - 3].is_finite() { y[i - 3] as f64 } else { 0.0 };
        let d3 = (s0 - 3.0 * s1 + 3.0 * s2 - s3) * 0.5;
        let ph = i % b;
        sum_q[ph] += d3 * d3;
        max_p[ph] = max_p[ph].max(d3.abs());
        cnt[ph] += 1;
    }

    let mut rms_je_phase: Vec<(usize, f64)> = (0..b)
        .map(|ph| {
            let rms = if cnt[ph] > 0 { (sum_q[ph] / cnt[ph] as f64).sqrt() } else { 0.0 };
            (ph, rms)
        })
        .collect();
    rms_je_phase.sort_by(|a, b| a.1.total_cmp(&b.1));

    let median_rms = rms_je_phase[b / 2].1;
    let (spitzen_phase, grenz_rms) = rms_je_phase[b - 1];
    let grenz_spitze = max_p[spitzen_phase];

    let grenz_rms_db = if grenz_rms > 0.0 { db(grenz_rms) } else { DB_BODEN };
    let innen_rms_db = if median_rms > 0.0 { db(median_rms) } else { DB_BODEN };
    let grenz_spitze_db = if grenz_spitze > 0.0 { db(grenz_spitze) } else { DB_BODEN };
    let ueberhoehung = if grenz_rms > 0.0 && median_rms > 0.0 {
        grenz_rms_db - innen_rms_db
    } else if grenz_rms > 0.0 {
        60.0
    } else {
        0.0
    };

    ZipperKanal {
        hochpass_rest_rms_dbfs: hp_rms_db,
        hochpass_rest_spitze_dbfs: hp_max_db,
        hochpass_basis_rms_dbfs: hp_basis_db,
        hochpass_ueberhoehung_db: hp_ueberh,
        block_grenz_rms_dbfs: grenz_rms_db,
        block_innen_rms_dbfs: innen_rms_db,
        block_grenz_spitze_dbfs: grenz_spitze_db,
        block_grenz_ueberhoehung_db: ueberhoehung,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aufnahme::KandidatInfo;
    use crate::kandidat::Parameter;

    /// Prüf-Kandidat mit wahlweise geglätteter/ungeglätteter Verstärkung, optionalem Tiefpass
    /// dahinter (prüft Tiefpass-/Oversampling-Blindheit) und wahlweiser Nur-Rechts-Stufe.
    struct GainKandidat {
        fs: u32,
        block: usize,
        geglattet_l: bool,
        geglattet_r: bool,
        tiefpass_hz: Option<f64>,
        ziel: f64,
        aktuell_l: f64,
        aktuell_r: f64,
        lp_l: [f64; 4],
        lp_r: [f64; 4],
        zeiten: Vec<u64>,
    }

    impl GainKandidat {
        fn neu(fs: u32, block: usize, geglattet_l: bool, geglattet_r: bool, tiefpass_hz: Option<f64>) -> Self {
            Self { fs, block, geglattet_l, geglattet_r, tiefpass_hz, ziel: 0.1, aktuell_l: 0.1, aktuell_r: 0.1, lp_l: [0.0; 4], lp_r: [0.0; 4], zeiten: Vec::new() }
        }
    }

    fn einpol_kaskade(x: f64, z: &mut [f64; 4], alpha: f64) -> f64 {
        let mut v = x;
        for s in z.iter_mut() {
            *s += alpha * (v - *s);
            v = *s;
        }
        v
    }

    impl Kandidat for GainKandidat {
        fn info(&self) -> KandidatInfo {
            KandidatInfo { name: "TestGain".into(), spec: "test".into(), ..Default::default() }
        }
        fn abtastrate(&self) -> u32 {
            self.fs
        }
        fn blockgroesse(&self) -> usize {
            self.block
        }
        fn latenz(&mut self) -> u32 {
            0
        }
        fn neu_starten(&mut self) -> Result<(), String> {
            self.aktuell_l = self.ziel;
            self.aktuell_r = self.ziel;
            self.lp_l = [0.0; 4];
            self.lp_r = [0.0; 4];
            Ok(())
        }
        fn rechnen(&mut self, ein: &Stereo) -> Result<Stereo, String> {
            let mut aus = ein.clone();
            let n = ein.len().max(1) as f64;
            let sl = if self.geglattet_l { (self.ziel - self.aktuell_l) / n } else { 0.0 };
            let sr = if self.geglattet_r { (self.ziel - self.aktuell_r) / n } else { 0.0 };
            if !self.geglattet_l {
                self.aktuell_l = self.ziel;
            }
            if !self.geglattet_r {
                self.aktuell_r = self.ziel;
            }
            let alpha = self.tiefpass_hz.map(|fc| 1.0 - (-2.0 * PI * fc / self.fs as f64).exp());
            for (l, r) in aus.l.iter_mut().zip(&mut aus.r) {
                if self.geglattet_l {
                    self.aktuell_l += sl;
                }
                if self.geglattet_r {
                    self.aktuell_r += sr;
                }
                let mut yl = (*l as f64) * self.aktuell_l;
                let mut yr = (*r as f64) * self.aktuell_r;
                if let Some(a) = alpha {
                    yl = einpol_kaskade(yl, &mut self.lp_l, a);
                    yr = einpol_kaskade(yr, &mut self.lp_r, a);
                }
                *l = yl as f32;
                *r = yr as f32;
            }
            Ok(aus)
        }
        fn blockzeiten_ns(&self) -> &[u64] {
            &self.zeiten
        }
        fn parameter(&mut self) -> Result<Vec<Parameter>, String> {
            Ok(vec![Parameter { id: 0, name: "Gain".into(), wert: self.ziel, standard: 0.5, text: String::new(), stufen: 0 }])
        }
        fn parameter_setzen(&mut self, _: u32, normiert: f64) -> Result<(), String> {
            self.ziel = normiert;
            Ok(())
        }
        fn parameter_setzen_text(&mut self, _: u32, _: &str) -> Result<(), String> {
            Err("unused".into())
        }
        fn parameter_text(&mut self, _: u32, _: f64) -> Result<String, String> {
            Ok(String::new())
        }
        fn zustand_holen(&mut self) -> Result<Vec<u8>, String> {
            Ok(Vec::new())
        }
        fn zustand_setzen(&mut self, _: &[u8]) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn erkennt_zipper_noise_und_laesst_geglattete_rampe_passieren() {
        let plan = KnobSweepPlan::standard(0, "Gain", 0.1, 1.0);

        let mut sauber = GainKandidat::neu(48_000, 128, true, true, None);
        let (erg_sauber, _) = messen(&mut sauber, &plan).unwrap();
        assert!(
            erg_sauber.bestanden(-70.0, 10.0),
            "Geglättete Rampe muss bestehen: d3={:.1}/{:+.1} dB, hp={:.1}/{:+.1} dB",
            erg_sauber.block_grenz_spitze_dbfs,
            erg_sauber.block_grenz_ueberhoehung_db,
            erg_sauber.hochpass_rest_spitze_dbfs,
            erg_sauber.hochpass_ueberhoehung_db
        );

        let mut stufig = GainKandidat::neu(48_000, 128, false, false, None);
        let (erg_stufig, _) = messen(&mut stufig, &plan).unwrap();
        assert!(!erg_stufig.bestanden(-70.0, 10.0), "Ungeglättete Stufen müssen durchfallen: {erg_stufig:?}");
        assert!(erg_stufig.block_grenz_ueberhoehung_db > 15.0);
    }

    #[test]
    fn erkennt_zipper_noise_auch_hinter_tiefpass_und_auf_kanal_rechts_allein() {
        let plan = KnobSweepPlan::standard(0, "Gain", 0.1, 1.0);

        // Ungeglättete Gain-Stufe hinter 6-kHz-Tiefpass (4-stufig): Hochpass-Residuum muss anschlagen!
        let mut hinter_lp = GainKandidat::neu(48_000, 128, false, false, Some(6000.0));
        let (erg_lp, _) = messen(&mut hinter_lp, &plan).unwrap();
        assert!(
            !erg_lp.bestanden(-70.0, 10.0),
            "Zipper hinter Tiefpass muss durchfallen: d3={:.1}/{:+.1}, hp={:.1}/{:+.1}",
            erg_lp.block_grenz_spitze_dbfs,
            erg_lp.block_grenz_ueberhoehung_db,
            erg_lp.hochpass_rest_spitze_dbfs,
            erg_lp.hochpass_ueberhoehung_db
        );

        // Nur Kanal R stufig, Kanal L sauber (keine Kanal-Maskierung!)
        let mut nur_r = GainKandidat::neu(48_000, 128, true, false, None);
        let (erg_r, _) = messen(&mut nur_r, &plan).unwrap();
        assert!(erg_r.links.bestanden(-70.0, 10.0));
        assert!(!erg_r.rechts.bestanden(-70.0, 10.0));
        assert!(!erg_r.bestanden(-70.0, 10.0));
    }
}
