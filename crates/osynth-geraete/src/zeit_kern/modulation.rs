//! Modulation, Filter, DC-Blocker, frequenzabhängige T60-Dämpfung und Ducking-Folger.
//!
//! Alle Bausteine sind 64-Bit-genau, allokationsfrei und direkt wiederverwendbar für Reverb,
//! Delay und den Folgeauftrag 0304 (Flanger, Phaser & Chorus).
use super::verzoegerung::bereinigen;
use std::f64::consts::{PI, TAU};

/// Wellenform für [`MehrphasenLfo`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LfoWelle {
    #[default]
    Sinus,
    Dreieck,
    /// Organisches, quasi-aperiodisches Analog-Driften aus drei inkommensurablen Sinustönen.
    Drift,
}

/// Quadratur- und Mehrphasen-LFO (0…1 Phasenakkumulator).
///
/// Erlaubt beliebige Phasenversätze (z. B. 16 phasenversetzte Hall-Modulatoren oder 4-Stimmen-Chorus)
/// aus einem einzigen Oszillator.
#[derive(Clone, Copy, Debug, Default)]
pub struct MehrphasenLfo {
    phase: f64,
    drift_b: f64,
    drift_c: f64,
}

impl MehrphasenLfo {
    pub fn neu(start_phase: f64) -> Self {
        let p = start_phase.rem_euclid(1.0);
        MehrphasenLfo {
            phase: p,
            drift_b: (p * 1.618_033_988_7).rem_euclid(1.0),
            drift_c: (p * 2.414_213_562_3).rem_euclid(1.0),
        }
    }

    /// Rückt die Phase für `rate_hz` bei `abtastrate` um ein Sample weiter.
    #[inline]
    pub fn weiter(&mut self, rate_hz: f64, abtastrate: f64) {
        let inc = (rate_hz.clamp(0.0, abtastrate * 0.25)) / abtastrate.max(1000.0);
        self.phase += inc;
        if self.phase >= 1.0 {
            self.phase -= self.phase.floor();
        }
        // Inkommensurable Verhältnisse (Goldener Schnitt & √2) für organisches Drift-Verhalten
        self.drift_b += inc * 1.618_033_988_7;
        if self.drift_b >= 1.0 {
            self.drift_b -= self.drift_b.floor();
        }
        self.drift_c += inc * 0.707_106_781_2;
        if self.drift_c >= 1.0 {
            self.drift_c -= self.drift_c.floor();
        }
    }

    /// Rückt die Phase in O(1) um `n` Samples weiter (für Stille-Schnellpfad ohne Drift).
    #[inline]
    pub fn weiter_n(&mut self, rate_hz: f64, abtastrate: f64, n: usize) {
        let inc = (rate_hz.clamp(0.0, abtastrate * 0.25)) / abtastrate.max(1000.0) * n as f64;
        self.phase = (self.phase + inc).rem_euclid(1.0);
        self.drift_b = (self.drift_b + inc * 1.618_033_988_7).rem_euclid(1.0);
        self.drift_c = (self.drift_c + inc * 0.707_106_781_2).rem_euclid(1.0);
    }

    /// Basis-Quadratur `(sin, cos)` der 3 Drift-Teiltöne (einmal je Sample statt 3×N `sin()`).
    #[inline]
    pub fn drift_basis(&self) -> [(f64, f64); 3] {
        [
            (TAU * self.phase).sin_cos(),
            (TAU * self.drift_b).sin_cos(),
            (TAU * self.drift_c).sin_cos(),
        ]
    }

    /// Vorberechnete `(sin, cos)`-Versatztabelle für `N` gleichmäßig verteilte Drift-Phasen (`i / N`).
    pub fn drift_tabelle<const N: usize>() -> [[(f64, f64); 3]; N] {
        std::array::from_fn(|i| {
            let v = i as f64 / N as f64;
            [
                (TAU * v).sin_cos(),
                (TAU * (v * 1.37)).sin_cos(),
                (TAU * (v * 2.19)).sin_cos(),
            ]
        })
    }

    /// Exakter Drift-Wert aus Basis-Quadratur und vorbereitetem Phasenversatz `sin(a+b) = sin(a)cos(b) + cos(a)sin(b)`.
    #[inline]
    pub fn drift_aus_basis(b: &[(f64, f64); 3], s: &[(f64, f64); 3]) -> f64 {
        0.55 * (b[0].0 * s[0].1 + b[0].1 * s[0].0)
            + 0.30 * (b[1].0 * s[1].1 + b[1].1 * s[1].0)
            + 0.15 * (b[2].0 * s[2].1 + b[2].1 * s[2].0)
    }

    /// Aktuelle Phase in `[0, 1)`.
    #[inline]
    pub fn phase(&self) -> f64 {
        self.phase
    }

    /// Quadratur-Ausgang `(sin, cos)` in `[-1, 1]`.
    #[inline]
    pub fn quadratur(&self) -> (f64, f64) {
        let w = TAU * self.phase;
        w.sin_cos()
    }

    /// Wert in `[-1, 1]` mit Phasenversatz `versatz` in `[0, 1)`.
    #[inline]
    pub fn wert(&self, welle: LfoWelle, versatz: f64) -> f64 {
        let p = (self.phase + versatz).rem_euclid(1.0);
        match welle {
            LfoWelle::Sinus => (TAU * p).sin(),
            LfoWelle::Dreieck => 1.0 - 4.0 * (p - 0.5).abs(),
            LfoWelle::Drift => {
                let pb = (self.drift_b + versatz * 1.37).rem_euclid(1.0);
                let pc = (self.drift_c + versatz * 2.19).rem_euclid(1.0);
                0.55 * (TAU * p).sin() + 0.30 * (TAU * pb).sin() + 0.15 * (TAU * pc).sin()
            }
        }
    }

    pub fn zuruecksetzen(&mut self, start_phase: f64) {
        *self = Self::neu(start_phase);
    }
}

/// 3-Phasen-Ensemble-LFO (Solina / ARP String Machine Geist):
///
/// Kombiniert einen langsamen Modulations-LFO (Nutzer-Rate) mit einem schnellen Vibrato-/Shimmer-LFO
/// (~6 Hz), jeweils exakt um `0°`, `120°` und `240°` phasenversetzt für drei schwebende Stimmen.
/// Komplett allokationsfrei und 64-Bit-genau.
#[derive(Clone, Copy, Debug)]
pub struct EnsembleLfo {
    phase_langsam: f64,
    phase_schnell: f64,
}

impl Default for EnsembleLfo {
    fn default() -> Self {
        Self::neu(0.0)
    }
}

impl EnsembleLfo {
    pub fn neu(start_phase: f64) -> Self {
        let p = start_phase.rem_euclid(1.0);
        EnsembleLfo {
            phase_langsam: p,
            phase_schnell: (p * 1.732_050_807_5).rem_euclid(1.0),
        }
    }

    /// Rückt beide Oszillatoren um ein Sample weiter.
    #[inline]
    pub fn weiter(&mut self, langsam_hz: f64, schnell_hz: f64, abtastrate: f64) {
        let sr = abtastrate.max(1000.0);
        self.phase_langsam += langsam_hz.clamp(0.0, sr * 0.25) / sr;
        if self.phase_langsam >= 1.0 {
            self.phase_langsam -= self.phase_langsam.floor();
        }
        self.phase_schnell += schnell_hz.clamp(0.0, sr * 0.25) / sr;
        if self.phase_schnell >= 1.0 {
            self.phase_schnell -= self.phase_schnell.floor();
        }
    }

    /// Rückt beide Oszillatoren in O(1) um `n` Samples weiter (für Stille-Schnellpfad).
    #[inline]
    pub fn weiter_n(&mut self, langsam_hz: f64, schnell_hz: f64, abtastrate: f64, n: usize) {
        let sr = abtastrate.max(1000.0);
        let nf = n as f64;
        self.phase_langsam = (self.phase_langsam + langsam_hz.clamp(0.0, sr * 0.25) / sr * nf).rem_euclid(1.0);
        self.phase_schnell = (self.phase_schnell + schnell_hz.clamp(0.0, sr * 0.25) / sr * nf).rem_euclid(1.0);
    }

    /// Liefert die 3 um 120° versetzten Ensemble-Werte in `[-1, 1]` (exakte 120°-Additionstheoreme:
    /// 2 `sin_cos()` statt 6 `sin()`).
    #[inline]
    pub fn werte(&self, schnell_anteil: f64, versatz: f64) -> [f64; 3] {
        const SQRT3_HALB: f64 = 0.866_025_403_784_438_6;
        let k = schnell_anteil.clamp(0.0, 0.5);
        let m = 1.0 - k;
        let (sl0, cl0) = (TAU * (self.phase_langsam + versatz)).sin_cos();
        let (ss0, cs0) = (TAU * (self.phase_schnell + versatz * 0.5)).sin_cos();
        let sl1 = -0.5 * sl0 + SQRT3_HALB * cl0;
        let sl2 = -0.5 * sl0 - SQRT3_HALB * cl0;
        let ss1 = -0.5 * ss0 + SQRT3_HALB * cs0;
        let ss2 = -0.5 * ss0 - SQRT3_HALB * cs0;
        [m * sl0 + k * ss0, m * sl1 + k * ss1, m * sl2 + k * ss2]
    }

    #[inline]
    pub fn phase(&self) -> f64 {
        self.phase_langsam
    }

    pub fn zuruecksetzen(&mut self, start_phase: f64) {
        *self = Self::neu(start_phase);
    }
}

/// Einpoliger Tiefpass (64-Bit, sprunginvariant).
#[derive(Clone, Copy, Debug, Default)]
pub struct EinpolTiefpass {
    z: f64,
    a: f64,
}

impl EinpolTiefpass {
    pub fn neu(hz: f64, abtastrate: f64) -> Self {
        let mut f = EinpolTiefpass { z: 0.0, a: 1.0 };
        f.setzen(hz, abtastrate);
        f
    }

    #[inline]
    pub fn setzen(&mut self, hz: f64, abtastrate: f64) {
        let sr = abtastrate.max(1000.0);
        let f = hz.clamp(1.0, sr * 0.49);
        self.a = 1.0 - (-TAU * f / sr).exp();
    }

    #[inline]
    pub fn schritt(&mut self, x: f64) -> f64 {
        let x = bereinigen(x);
        self.z = bereinigen(self.z + self.a * (x - self.z));
        self.z
    }

    #[inline]
    pub fn still(&self) -> bool {
        self.z.abs() < 1e-18
    }

    pub fn zuruecksetzen(&mut self) {
        self.z = 0.0;
    }
}

/// Einpoliger Hochpass (Komplement zu [`EinpolTiefpass`]).
#[derive(Clone, Copy, Debug, Default)]
pub struct EinpolHochpass {
    lp: EinpolTiefpass,
}

impl EinpolHochpass {
    pub fn neu(hz: f64, abtastrate: f64) -> Self {
        EinpolHochpass { lp: EinpolTiefpass::neu(hz, abtastrate) }
    }

    #[inline]
    pub fn setzen(&mut self, hz: f64, abtastrate: f64) {
        self.lp.setzen(hz, abtastrate);
    }

    #[inline]
    pub fn schritt(&mut self, x: f64) -> f64 {
        let x = bereinigen(x);
        bereinigen(x - self.lp.schritt(x))
    }

    #[inline]
    pub fn still(&self) -> bool {
        self.lp.still()
    }

    pub fn zuruecksetzen(&mut self) {
        self.lp.zuruecksetzen();
    }
}

/// 64-Bit-DC-Blocker (~8 Hz Eckfrequenz) gegen Gleichanteil aus Sättigung und Rückkopplung.
#[derive(Clone, Copy, Debug)]
pub struct DcBlocker {
    r: f64,
    x1: f64,
    y1: f64,
}

impl Default for DcBlocker {
    fn default() -> Self {
        Self::neu(48_000.0)
    }
}

impl DcBlocker {
    pub fn neu(abtastrate: f64) -> Self {
        let sr = abtastrate.max(1000.0);
        let r = (-TAU * 8.0 / sr).exp().clamp(0.95, 0.9999);
        DcBlocker { r, x1: 0.0, y1: 0.0 }
    }

    #[inline]
    pub fn schritt(&mut self, x: f64) -> f64 {
        let x = bereinigen(x);
        let y = bereinigen(x - self.x1 + self.r * self.y1);
        self.x1 = x;
        self.y1 = y;
        y
    }

    #[inline]
    pub fn still(&self) -> bool {
        self.x1.abs() < 1e-18 && self.y1.abs() < 1e-18
    }

    pub fn zuruecksetzen(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }
}

/// 64-Bit-TPT-SVF (Zero-Delay Feedback) für resonante Feedback-Filter (LP/HP/BP/Shelf).
///
/// `(B)` Andrew Simper / Vadim Zavalishin: bleibt auch bei schneller Modulation stabil und
/// verzerrungsfrei.
#[derive(Clone, Copy, Debug)]
pub struct TptSvf {
    g: f64,
    k: f64,
    a1: f64,
    a2: f64,
    a3: f64,
    ic1: f64,
    ic2: f64,
}

impl Default for TptSvf {
    fn default() -> Self {
        Self::neu(1000.0, std::f64::consts::FRAC_1_SQRT_2, 48_000.0)
    }
}

impl TptSvf {
    pub fn neu(hz: f64, q: f64, abtastrate: f64) -> Self {
        let mut s = TptSvf { g: 0.0, k: 1.0, a1: 0.0, a2: 0.0, a3: 0.0, ic1: 0.0, ic2: 0.0 };
        s.setzen(hz, q, abtastrate);
        s
    }

    #[inline]
    pub fn setzen(&mut self, hz: f64, q: f64, abtastrate: f64) {
        let sr = abtastrate.max(1000.0);
        let f = hz.clamp(15.0, sr * 0.46);
        let q = q.clamp(0.3, 12.0);
        let g = (PI * f / sr).tan();
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        self.g = g;
        self.k = k;
        self.a1 = a1;
        self.a2 = a2;
        self.a3 = a3;
    }

    /// Rechnet den Kernzustand und liefert `(lp, bp, hp)`.
    #[inline]
    pub fn schritt_alle(&mut self, x: f64) -> (f64, f64, f64) {
        let x = bereinigen(x);
        let v3 = x - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = bereinigen(2.0 * v1 - self.ic1);
        self.ic2 = bereinigen(2.0 * v2 - self.ic2);
        let lp = v2;
        let bp = v1;
        let hp = x - self.k * v1 - v2;
        (bereinigen(lp), bereinigen(bp), bereinigen(hp))
    }

    #[inline]
    pub fn tiefpass(&mut self, x: f64) -> f64 {
        self.schritt_alle(x).0
    }

    #[inline]
    pub fn hochpass(&mut self, x: f64) -> f64 {
        self.schritt_alle(x).2
    }

    #[inline]
    pub fn bandpass(&mut self, x: f64) -> f64 {
        self.schritt_alle(x).1
    }

    /// Exaktes 64-Bit-TPT-Glockenfilter (Peaking EQ): `gain_faktor = 10^(gain_db / 20)`.
    /// Bei DC und Nyquist exakt 0 dB, bei der Mittenfrequenz exakt `gain_faktor`.
    #[inline]
    pub fn glocke(&mut self, x: f64, gain_faktor: f64) -> f64 {
        let (_, bp, _) = self.schritt_alle(x);
        bereinigen(x + (gain_faktor - 1.0) * self.k * bp)
    }

    #[inline]
    pub fn still(&self) -> bool {
        self.ic1.abs() < 1e-18 && self.ic2.abs() < 1e-18
    }

    pub fn zuruecksetzen(&mut self) {
        self.ic1 = 0.0;
        self.ic2 = 0.0;
    }
}

/// Frequenzabhängiges T60-Dämpfungsfilter für Feedback-Delay-Netzwerke und Plattenhall.
///
/// `(B)` Proportionale Absorption nach Jot (1991): Für jede Leitung der Dauer `tau_s` werden
/// Bass-, Mitten- und Höhen-Dämpfung so gewählt, dass der Betragsgang für alle Frequenzen
/// strikt `< 1` (unbedingt passiv) bleibt und die Abklingzeiten über alle Kanäle eines FDN
/// exakt gleichmäßig verlaufen:
/// * Bässe unter `uebergang_hz`: `T60_low = decay_s · bass_mult`
/// * Mitten: `T60_mid = decay_s`
/// * Höhen oberhalb `daempfung_hz`: rascheres Abklingen über einpolige Höhen-Absorption.
#[derive(Clone, Copy, Debug, Default)]
pub struct DaempfungsFilter {
    /// Einpoliger Crossover für Bass/Mitte
    z_xover: f64,
    a_xover: f64,
    /// Einpoliger Tiefpass für Höhen-Dämpfung
    z_damp: f64,
    a_damp: f64,
    g_low: f64,
    g_mid: f64,
    /// Anteil der Höhen-Absenkung je Durchgang (`0` = keine Extra-HF-Dämpfung, `< 1` = starke HF-Dämpfung)
    hf_misch: f64,
}

/// Gemeinsame vorberechnete Parameter für alle Kanäle eines FDN (spart wiederholte `exp`/`ln`).
#[derive(Clone, Copy, Debug)]
pub struct DaempfungsSatz {
    sr: f64,
    a_xover: f64,
    a_damp: f64,
    k_mid: f64,
    k_low: f64,
    k_hi: f64,
    freeze: bool,
}

impl DaempfungsSatz {
    pub fn neu(decay_s: f64, bass_mult: f64, uebergang_hz: f64, daempfung_hz: f64, freeze: bool, abtastrate: f64) -> Self {
        const LN10_MAL_3: f64 = 3.0 * std::f64::consts::LN_10;
        let sr = abtastrate.max(1000.0);
        let fx = uebergang_hz.clamp(60.0, sr * 0.25);
        let a_xover = 1.0 - (-TAU * fx / sr).exp();
        let fd = daempfung_hz.clamp(400.0, sr * 0.48);
        let a_damp = 1.0 - (-TAU * fd / sr).exp();
        if freeze {
            return DaempfungsSatz { sr, a_xover, a_damp, k_mid: 0.0, k_low: 0.0, k_hi: 0.0, freeze: true };
        }
        let t_mid = decay_s.clamp(0.15, 60.0);
        let t_low = (t_mid * bass_mult.clamp(0.2, 3.0)).clamp(0.12, 80.0);
        let hell_norm = ((fd.ln() - 500.0f64.ln()) / (20_000.0f64.ln() - 500.0f64.ln())).clamp(0.0, 1.0);
        let hf_verhaeltnis = 0.12 + 0.86 * hell_norm * hell_norm;
        let t_hi = (t_mid * hf_verhaeltnis).clamp(0.06, t_mid);
        DaempfungsSatz {
            sr,
            a_xover,
            a_damp,
            k_mid: -LN10_MAL_3 / t_mid,
            k_low: -LN10_MAL_3 / t_low,
            k_hi: -LN10_MAL_3 / t_hi,
            freeze: false,
        }
    }
}

impl DaempfungsFilter {
    pub fn neu() -> Self {
        Self::default()
    }

    /// Koeffizienten aus einem gemeinsamen [`DaempfungsSatz`] übernehmen (für 8-/16-Kanal-FDNs).
    #[inline]
    pub fn konfigurieren_mit(&mut self, tau_s: f64, s: &DaempfungsSatz) {
        let tau = tau_s.clamp(1.0 / s.sr, 2.0);
        self.a_xover = s.a_xover;
        self.a_damp = s.a_damp;
        if s.freeze {
            self.g_mid = 1.0;
            self.g_low = 1.0;
            self.hf_misch = 0.0;
            return;
        }
        self.g_mid = (s.k_mid * tau).exp().clamp(0.0, 0.9999);
        self.g_low = (s.k_low * tau).exp().clamp(0.0, 0.9999);
        let g_hi = (s.k_hi * tau).exp().clamp(0.0, self.g_mid);
        let faktor = if self.g_mid > 1e-9 { (g_hi / self.g_mid).clamp(0.0, 1.0) } else { 1.0 };
        self.hf_misch = (1.0 - faktor).clamp(0.0, 0.96);
    }

    /// Koeffizienten für eine Leitung der Dauer `tau_s` (Sekunden) bei `abtastrate` berechnen.
    #[inline]
    pub fn konfigurieren(
        &mut self,
        tau_s: f64,
        decay_s: f64,
        bass_mult: f64,
        uebergang_hz: f64,
        daempfung_hz: f64,
        freeze: bool,
        abtastrate: f64,
    ) {
        let satz = DaempfungsSatz::neu(decay_s, bass_mult, uebergang_hz, daempfung_hz, freeze, abtastrate);
        self.konfigurieren_mit(tau_s, &satz);
    }

    #[inline]
    pub fn schritt(&mut self, x: f64) -> f64 {
        let x = bereinigen(x);
        // 1. Komplementäre Bass-/Mitten-Weiche (unbedingt passiv, da max(g_low, g_mid) <= 1)
        self.z_xover = bereinigen(self.z_xover + self.a_xover * (x - self.z_xover));
        let lo = self.z_xover;
        let hi = x - lo;
        let y1 = self.g_low * lo + self.g_mid * hi;
        // 2. Proportionale Höhen-Dämpfung (konvexe Mischung aus y1 und LP(y1) -> stets passiv)
        self.z_damp = bereinigen(self.z_damp + self.a_damp * (y1 - self.z_damp));
        bereinigen(y1 + self.hf_misch * (self.z_damp - y1))
    }

    pub fn zuruecksetzen(&mut self) {
        self.z_xover = 0.0;
        self.z_damp = 0.0;
    }
}

/// Stereo-verknüpfter Ducking-Hüllkurvenfolger (für Hall & Delay).
///
/// Senkt das Effektsignal musikalisch ab, solange das Trockensignal (oder die externe Sidechain)
/// aktiv ist, und lässt den Hall/Echo in Pausen sauber aufblühen.
#[derive(Clone, Copy, Debug)]
pub struct DuckingFolger {
    huell: f64,
    a_att: f64,
    a_rel: f64,
    akt_gr_db: f64,
}

impl DuckingFolger {
    pub fn neu(abtastrate: f64) -> Self {
        let sr = abtastrate.max(1000.0);
        DuckingFolger {
            huell: 0.0,
            a_att: 1.0 - (-1.0 / (0.005 * sr)).exp(),
            a_rel: 1.0 - (-1.0 / (0.200 * sr)).exp(),
            akt_gr_db: 0.0,
        }
    }

    /// Rechnet ein Stereo-Detektorsample und liefert den linearen Gain-Faktor für das Wet-Signal
    /// in `(0.03..=1.0]`. `staerke`: `0.0..=1.0`.
    #[inline]
    pub fn schritt(&mut self, l: f64, r: f64, staerke: f64) -> f64 {
        let pegel = bereinigen(l).abs().max(bereinigen(r).abs());
        let a = if pegel > self.huell { self.a_att } else { self.a_rel };
        self.huell = bereinigen(self.huell + a * (pegel - self.huell));
        let s = staerke.clamp(0.0, 1.0);
        // Lineare Schwelle für −34 dBFS (`10^(-34/20)`): spart `log10` + `exp` bei Stille/leisen Pegeln
        const SCHWELLE_LIN: f64 = 0.019_952_623_149_688_796;
        if s <= 1e-6 || self.huell <= SCHWELLE_LIN {
            self.akt_gr_db = 0.0;
            return 1.0;
        }
        // Weiche Ducking-Kurve: ab ca. −34 dBFS spürbar, bei 0 dBFS bis zu −24 dB Absenkung bei 100 %
        let det_db = 20.0 * self.huell.log10();
        let ueber = (det_db + 34.0).max(0.0);
        let gr_db = (ueber * 0.72 * s).min(24.0 * s);
        self.akt_gr_db = gr_db;
        crate::bausteine::glaettung::db_zu_faktor(-gr_db)
    }

    /// Aktuelle Ducking-Pegelminderung in dB (≥ 0, für die Anzeige).
    #[inline]
    pub fn minderung_db(&self) -> f64 {
        self.akt_gr_db
    }

    #[inline]
    pub fn still(&self) -> bool {
        self.huell.abs() < 1e-18 && self.akt_gr_db == 0.0
    }

    pub fn zuruecksetzen(&mut self) {
        self.huell = 0.0;
        self.akt_gr_db = 0.0;
    }
}
