//! Automatisierte Parameterfahrten („Knob-Sweeps“) und Zipper-Noise-Erkennung.
//!
//! Fährt einen Parameter des Kandidaten Block für Block stetig über seinen Bereich, während ein
//! sauberer Dauerton anliegt, und trennt echte Blockgrenzen-Klicks (Zipper-Noise) von glatten
//! regulären Obertönen nichtlinearer Geräte:
//! 1. **Hochpass-Residuum** (4.-Ordnung-Butterworth oberhalb von min(4 kHz, 0,25·fs)) während der
//!    Rampe im Vergleich zum eingeschwungenen Zustand.
//! 2. **Phasen-gebündelte 3. Differenz** (`d3[n] = (y[n] − 3y[n−1] + 3y[n−2] − y[n−3]) / 8`),
//!    gruppiert nach `n mod Blockgröße`: Glatte Signale und stetige Sättigungs-Obertöne verteilen
//!    sich gleichmäßig auf alle Block-Phasen (~0 dB Überhöhung), während ungeglättete
//!    Parametersprünge periodisch an einer festen Block-Phase einschlagen (unabhängig von der
//!    Latenz des Geräts).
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
    /// Frequenz des Trägertons in Hz (Vorgabe 250 Hz)
    pub ton_hz: f64,
    /// Pegel des Trägertons in dBFS (Vorgabe −12 dBFS)
    pub pegel_dbfs: f64,
    /// Eingeschwungener Vorlauf vor der Rampe in Sekunden
    pub vorlauf_s: f64,
    /// Dauer der kontinuierlichen Rampe in Sekunden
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
            ton_hz: 250.0,
            pegel_dbfs: -12.0,
            vorlauf_s: 0.15,
            rampe_s: 0.75,
            nachlauf_s: 0.15,
        }
    }
}

/// Auswertung einer Parameterfahrt hinsichtlich Zipper-Noise.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ZipperErgebnis {
    pub param_id: u32,
    pub param_name: String,
    pub von_normiert: f64,
    pub bis_normiert: f64,
    pub abtastrate: u32,
    pub blockgroesse: usize,
    /// RMS des Hochpass-Residuums während der Parameter-Rampe (dBFS)
    pub hochpass_rest_rms_dbfs: f64,
    /// Spitze des Hochpass-Residuums während der Parameter-Rampe (dBFS)
    pub hochpass_rest_spitze_dbfs: f64,
    /// RMS des Hochpass-Residuums im eingeschwungenen Zustand (Basislinie, dBFS)
    pub hochpass_basis_rms_dbfs: f64,
    /// Größter Phasen-RMS der 3. Differenz (spürt blockperiodische Sprünge unabhängig von Latenz auf)
    pub block_grenz_rms_dbfs: f64,
    /// Median-Phasen-RMS der 3. Differenz (Hintergrund innerhalb der Blöcke)
    pub block_innen_rms_dbfs: f64,
    /// Spitze der 3. Differenz auf der lautesten Block-Phase (dBFS)
    pub block_grenz_spitze_dbfs: f64,
    /// Überhöhung der lautesten Block-Phase gegenüber dem Block-Inneren (`block_grenz_rms − block_innen_rms`, dB)
    pub block_grenz_ueberhoehung_db: f64,
    /// Anzahl nicht-endlicher Samples während der Fahrt
    pub nan_oder_inf: usize,
}

impl ZipperErgebnis {
    /// Ob Zipper-Noise die Grenze überschreitet: sowohl absoluter Klick-Pegel über `grenze_dbfs`
    /// als auch klare Blockgrenzen-Überhöhung (> `ueberhoehung_grenze_db`, Vorgabe 6 dB), oder NaN/Inf.
    pub fn bestanden(&self, grenze_dbfs: f64, ueberhoehung_grenze_db: f64) -> bool {
        if self.nan_oder_inf > 0 {
            return false;
        }
        let klick_ueber_grenze = self.block_grenz_spitze_dbfs > grenze_dbfs && self.block_grenz_ueberhoehung_db > ueberhoehung_grenze_db;
        !klick_ueber_grenze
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

    // Startwert setzen und sauber neu starten (eingerasteter Anfangszustand)
    kandidat.parameter_setzen(plan.param_id, plan.von_normiert)?;
    kandidat.neu_starten()?;
    let latenz = kandidat.latenz() as usize;

    let bloecke_fuer = |s: f64| ((s * fs as f64 / block as f64).round() as usize).max(2);
    let vor_bloecke = bloecke_fuer(plan.vorlauf_s);
    let ramp_bloecke = bloecke_fuer(plan.rampe_s).max(8);
    let nach_bloecke = bloecke_fuer(plan.nachlauf_s) + latenz.div_ceil(block);
    let gesamt_bloecke = vor_bloecke + ramp_bloecke + nach_bloecke;
    let gesamt_samples = gesamt_bloecke * block;

    let amp = 10f64.powf(plan.pegel_dbfs / 20.0);
    let blende = (fs as usize / 200).max(16).min(vor_bloecke * block / 2);

    let mut aus_l = Vec::with_capacity(gesamt_samples);
    let mut aus_r = Vec::with_capacity(gesamt_samples);
    let mut ein_block_l = vec![0.0f32; block];

    for blk in 0..gesamt_bloecke {
        // Während der Rampe vor jedem Block den Parameter stetig weiterdrehen
        if blk >= vor_bloecke && blk < vor_bloecke + ramp_bloecke {
            let t = (blk - vor_bloecke + 1) as f64 / ramp_bloecke as f64;
            let wert = (plan.von_normiert + (plan.bis_normiert - plan.von_normiert) * t).clamp(0.0, 1.0);
            kandidat.parameter_setzen(plan.param_id, wert)?;
        }
        let start = blk * block;
        for i in 0..block {
            let n = start + i;
            let mut s = amp * (2.0 * PI * plan.ton_hz * n as f64 / fs as f64).sin();
            if n < blende {
                s *= 0.5 * (1.0 - (PI * n as f64 / blende as f64).cos());
            }
            ein_block_l[i] = s as f32;
        }
        let ein = Stereo { l: ein_block_l.clone(), r: ein_block_l.clone() };
        let teil = kandidat.rechnen(&ein)?;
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
    let e_l = auswerten_kanal(l, abtastrate, blockgroesse, rampe_start, rampe_ende);
    let e_r = auswerten_kanal(r, abtastrate, blockgroesse, rampe_start, rampe_ende);
    // Schlechteren Kanal (höheres Zipper-Risiko) melden
    let besser_r = e_r.block_grenz_spitze_dbfs > e_l.block_grenz_spitze_dbfs;
    let w = if besser_r { e_r } else { e_l };
    ZipperErgebnis {
        param_id: plan.param_id,
        param_name: plan.param_name.clone(),
        von_normiert: plan.von_normiert,
        bis_normiert: plan.bis_normiert,
        abtastrate,
        blockgroesse,
        hochpass_rest_rms_dbfs: w.hochpass_rest_rms_dbfs,
        hochpass_rest_spitze_dbfs: w.hochpass_rest_spitze_dbfs,
        hochpass_basis_rms_dbfs: w.hochpass_basis_rms_dbfs,
        block_grenz_rms_dbfs: w.block_grenz_rms_dbfs,
        block_innen_rms_dbfs: w.block_innen_rms_dbfs,
        block_grenz_spitze_dbfs: w.block_grenz_spitze_dbfs,
        block_grenz_ueberhoehung_db: w.block_grenz_ueberhoehung_db,
        nan_oder_inf,
    }
}

struct KanalZipper {
    hochpass_rest_rms_dbfs: f64,
    hochpass_rest_spitze_dbfs: f64,
    hochpass_basis_rms_dbfs: f64,
    block_grenz_rms_dbfs: f64,
    block_innen_rms_dbfs: f64,
    block_grenz_spitze_dbfs: f64,
    block_grenz_ueberhoehung_db: f64,
}

fn auswerten_kanal(y: &[f32], abtastrate: u32, blockgroesse: usize, rampe_start: usize, rampe_ende: usize) -> KanalZipper {
    let n = y.len();
    let b = blockgroesse.max(4);
    let fs = abtastrate.max(1) as f64;
    let fc = (4000.0f64).min(0.25 * fs);
    // 4.-Ordnung-Butterworth-Hochpass (zwei Biquads in Serie)
    let mut hp1 = Biquad::hochpass(fs, fc, 0.541_196_100_146_197);
    let mut hp2 = Biquad::hochpass(fs, fc, 1.306_562_964_876_376_6);

    let mut hp = vec![0.0f64; n];
    for (i, &v) in y.iter().enumerate() {
        let s = if v.is_finite() { v as f64 } else { 0.0 };
        hp[i] = hp2.prozess(hp1.prozess(s));
    }

    // Eingeschwungene Basislinie: zweites Drittel des Vorlaufs (nach Filter-Einschwingen)
    let basis_von = (rampe_start / 2).min(n);
    let basis_bis = rampe_start.saturating_sub(b).max(basis_von).min(n);
    let basis_rms = if basis_bis > basis_von {
        let q: f64 = hp[basis_von..basis_bis].iter().map(|v| v * v).sum();
        (q / (basis_bis - basis_von) as f64).sqrt()
    } else {
        0.0
    };

    // Rampe ohne den allerersten und allerletzten Block (Übergang in/aus Rampe)
    let r_von = (rampe_start + b).min(n);
    let r_bis = rampe_ende.saturating_sub(b).max(r_von).min(n);
    let (mut hp_q, mut hp_max) = (0.0f64, 0.0f64);
    for &v in &hp[r_von..r_bis] {
        hp_q += v * v;
        hp_max = hp_max.max(v.abs());
    }
    let hp_rms = if r_bis > r_von { (hp_q / (r_bis - r_von) as f64).sqrt() } else { 0.0 };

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

    KanalZipper {
        hochpass_rest_rms_dbfs: if hp_rms > 0.0 { db(hp_rms) } else { DB_BODEN },
        hochpass_rest_spitze_dbfs: if hp_max > 0.0 { db(hp_max) } else { DB_BODEN },
        hochpass_basis_rms_dbfs: if basis_rms > 0.0 { db(basis_rms) } else { DB_BODEN },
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

    /// Prüf-Kandidat mit wahlweise geglätteter oder ungeglätteter Verstärkung.
    struct GainKandidat {
        fs: u32,
        block: usize,
        geglattet: bool,
        ziel: f64,
        aktuell: f64,
        zeiten: Vec<u64>,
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
            self.aktuell = self.ziel;
            Ok(())
        }
        fn rechnen(&mut self, ein: &Stereo) -> Result<Stereo, String> {
            let mut aus = ein.clone();
            let schritt = if self.geglattet { (self.ziel - self.aktuell) / ein.len().max(1) as f64 } else { 0.0 };
            if !self.geglattet {
                self.aktuell = self.ziel;
            }
            for (l, r) in aus.l.iter_mut().zip(&mut aus.r) {
                if self.geglattet {
                    self.aktuell += schritt;
                }
                let g = self.aktuell as f32;
                *l *= g;
                *r *= g;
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

        let mut sauber = GainKandidat { fs: 48_000, block: 128, geglattet: true, ziel: 0.1, aktuell: 0.1, zeiten: Vec::new() };
        let (erg_sauber, _) = messen(&mut sauber, &plan).unwrap();
        assert!(
            erg_sauber.bestanden(-70.0, 10.0),
            "Geglättete Rampe muss bestehen: spitze={:.1} dBFS, ueberhoehung={:.1} dB",
            erg_sauber.block_grenz_spitze_dbfs,
            erg_sauber.block_grenz_ueberhoehung_db
        );

        let mut stufig = GainKandidat { fs: 48_000, block: 128, geglattet: false, ziel: 0.1, aktuell: 0.1, zeiten: Vec::new() };
        let (erg_stufig, _) = messen(&mut stufig, &plan).unwrap();
        assert!(
            !erg_stufig.bestanden(-70.0, 10.0),
            "Ungeglättete Stufen müssen durchfallen: spitze={:.1} dBFS, ueberhoehung={:.1} dB",
            erg_stufig.block_grenz_spitze_dbfs,
            erg_stufig.block_grenz_ueberhoehung_db
        );
        assert!(erg_stufig.block_grenz_ueberhoehung_db > 15.0, "Überhöhung {:.1} dB", erg_stufig.block_grenz_ueberhoehung_db);
    }
}
