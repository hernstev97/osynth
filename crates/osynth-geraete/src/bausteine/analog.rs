//! Gemeinsame Analog-Sättigungs- und Übertrager-Bausteine für das OSYNTH-Analog-Rack
//! (`OSYNTH Kompressor` OSY-72, `OSYNTH Opto-2A` OSY-231, `OSYNTH Passiv-EQ 1A` OSY-232).
//!
//! # Aufbau der Röhren- & Übertrager-Sättigungsstufe ([`RoehrenStufe`])
//! Das Nutzsignal läuft unberührt durch (0 Samples gemeldete Latenz, kein Phasenfehler im
//! Direktpfad); nur der **harmonische Zusatz** wird bei 4-facher IIR-Überabtastung gerechnet:
//!
//! 1. **Nyquist-Kerbe ([`NyquistKerbe`]):** Sperrt Bildfrequenzen direkt an der Nyquist-Kante
//!    der Basisrate (wie in `eq/charakter.rs`), sodass selbst Töne bis 20 kHz kein Aliasing
//!    erzeugen.
//! 2. **Bass-Fluss-Vorbetonung ([`FlussGlied`]):** Tiefen-Shelf erster Ordnung (auf `1,0` bei
//!    1 kHz normiert) vor der Nichtlinearität und sein exakter Kehrwert dahinter (`FLUSS`-Muster
//!    aus `eq/charakter.rs`). Tieffrequente Töne sättigen den virtuellen Übertragerkern
//!    spürbar früher und kräftiger als Mitten/Höhen, während der lineare Frequenzgang
//!    unverändert bleibt.
//! 3. **ADAA1-Monombasis (`w²`, `w³`, `w⁵`) mit weicher C¹-Sättigungsdecke:** Jedes
//!    Monom läuft durch ein eigenes zustandsloses [`Adaa1`]-Glied mit exakter analytischer
//!    Stammfunktion (keine Parameter-Sprung-Artefakte!). Dahinter entstehen:
//!    * **T2 (2. Harmonische, Röhrentriode / asymmetrischer Übertrager):** `2 · adaa2(w)` durch
//!      einen 1-Pol-DC-Blocker im 4×-Pfad (entfernt jeden Gleichanteil exakt!).
//!    * **T3 & T5 (3. und 5. Harmonische, Kern-/FET-/VCA-Symmetrie):** amplitudenskaliert mit
//!      lokaler Leistung `r²` gegen [`ZweiPunktMittel`] (exakter 0,5-Sample-Abgleich zu ADAA1 →
//!      Grundwelle unverändert!).
//! 4. **Echter Eingangspegel-Einfluss (`pegel_einfluss`):** Mischt kontinuierlich zwischen
//!    hüllkurvennormierter Färbung und physikalischem Eingangspegel-Antrieb (heißes Anfahren
//!    wärmt merklich stärker auf; Stille bleibt exakt `0.0`).
//! 5. **Seidiger Oberton-Roll-Off (`hoehen_daempfung_hz`):** 1-Pol-Tiefpass auf dem
//!    Oberton-Zusatz hinter dem Sättiger.
//!
//! # Invarianten
//! * **Stille bleibt exakt `0.0`** (kein Eigenrauschen, kein DC-Rest).
//! * **0 Samples gemeldete Latenz.**
//! * **Zero-Alloc im Audio-Thread** (keine Heap-Allokationen in `schritt`, `einstellen`,
//!   `zuruecksetzen`, `beruhigen`).
use super::huellkurve::koeff;
use super::saettigung::{Adaa1, Kennlinie, ZweiPunktMittel};
use super::ueberabtastung::{Hoch4, Runter4};
use std::f64::consts::PI;

/// Release der Spitzenhüllkurve, auf die das Signal normiert wird (lang genug für 40 Hz).
const HUELLE_RELEASE_S: f64 = 0.20;
/// Lokale Leistungsschätzung für amplitudenrichtige T3/T5-Grundton-Kompensation.
const LEISTUNG_S: f64 = 0.030;
/// Bezugspegel (−12 dBFS ≈ Studio-Arbeitspegel) für den Eingangspegel-Einfluss (`pegel_einfluss`).
const PEGEL_BEZUG: f64 = 0.25;
/// Nachlauf-Samples nach Abschalten, damit Filter sauber ausklingen.
const NACHLAUF: u32 = 256;
/// Grenzfrequenz des DC-Blockers im 4×-überabgetasteten T2-Zweig (Hz; bei 200 Hz nur −0,06 dB).
const DC_BLOCKER_HZ: f64 = 25.0;
/// Weiche Sättigungsgrenze der ADAA1-Monombasis (`|w| <= L`: exaktes Polynom, darüber C¹-Knie).
const BASIS_L: f64 = 2.5;
/// Breite des C¹-Übergangsknies oberhalb von [`BASIS_L`].
const BASIS_K: f64 = 1.0;

// ---------------------------------------------------------------------------
// ADAA1-Monombasis mit C¹-Sättigungsdecke (zustandslose, feste Kennlinien!)
// ---------------------------------------------------------------------------

/// `f(w) = w²` für `|w| ≤ L`, darüber glatter C¹-Einlauf in eine feste Decke (gerade Funktion).
#[derive(Clone, Copy, Debug)]
struct BasisQuadrat;

impl Kennlinie for BasisQuadrat {
    #[inline]
    fn f(&self, w: f64) -> f64 {
        let u = w.abs();
        if u <= BASIS_L {
            u * u
        } else if u < BASIS_L + BASIS_K {
            let d = u - BASIS_L;
            let s = 2.0 * BASIS_L;
            BASIS_L * BASIS_L + s * (d - 0.5 * d * d / BASIS_K)
        } else {
            BASIS_L * BASIS_L + BASIS_L * BASIS_K
        }
    }

    #[inline]
    fn f0(&self, w: f64) -> f64 {
        let u = w.abs();
        let val = if u <= BASIS_L {
            (u * u * u) / 3.0
        } else {
            let l2 = BASIS_L * BASIS_L;
            let l3 = l2 * BASIS_L;
            let s = 2.0 * BASIS_L;
            let f0_l = l3 / 3.0;
            if u < BASIS_L + BASIS_K {
                let d = u - BASIS_L;
                f0_l + l2 * d + s * (0.5 * d * d - (d * d * d) / (6.0 * BASIS_K))
            } else {
                let k = BASIS_K;
                let f0_lk = f0_l + l2 * k + s * (0.5 * k * k - (k * k * k) / (6.0 * k));
                let decke = l2 + BASIS_L * k;
                f0_lk + decke * (u - BASIS_L - k)
            }
        };
        val.copysign(w)
    }
}

/// `f(w) = w³` für `|w| ≤ L`, darüber glatter C¹-Einlauf in eine feste Decke (ungerade Funktion).
#[derive(Clone, Copy, Debug)]
struct BasisKubisch;

impl Kennlinie for BasisKubisch {
    #[inline]
    fn f(&self, w: f64) -> f64 {
        let u = w.abs();
        let val = if u <= BASIS_L {
            u * u * u
        } else {
            let l2 = BASIS_L * BASIS_L;
            let l3 = l2 * BASIS_L;
            let s = 3.0 * l2;
            if u < BASIS_L + BASIS_K {
                let d = u - BASIS_L;
                l3 + s * (d - 0.5 * d * d / BASIS_K)
            } else {
                l3 + 0.5 * s * BASIS_K
            }
        };
        val.copysign(w)
    }

    #[inline]
    fn f0(&self, w: f64) -> f64 {
        let u = w.abs();
        if u <= BASIS_L {
            let u2 = u * u;
            0.25 * u2 * u2
        } else {
            let l2 = BASIS_L * BASIS_L;
            let l3 = l2 * BASIS_L;
            let l4 = l2 * l2;
            let s = 3.0 * l2;
            let f0_l = 0.25 * l4;
            if u < BASIS_L + BASIS_K {
                let d = u - BASIS_L;
                f0_l + l3 * d + s * (0.5 * d * d - (d * d * d) / (6.0 * BASIS_K))
            } else {
                let k = BASIS_K;
                let f0_lk = f0_l + l3 * k + s * (0.5 * k * k - (k * k * k) / (6.0 * k));
                let decke = l3 + 0.5 * s * k;
                f0_lk + decke * (u - BASIS_L - k)
            }
        }
    }
}

/// `f(w) = w⁵` für `|w| ≤ L`, darüber glatter C¹-Einlauf in eine feste Decke (ungerade Funktion).
#[derive(Clone, Copy, Debug)]
struct BasisFuenf;

impl Kennlinie for BasisFuenf {
    #[inline]
    fn f(&self, w: f64) -> f64 {
        let u = w.abs();
        let val = if u <= BASIS_L {
            let u2 = u * u;
            u2 * u2 * u
        } else {
            let l2 = BASIS_L * BASIS_L;
            let l4 = l2 * l2;
            let l5 = l4 * BASIS_L;
            let s = 5.0 * l4;
            if u < BASIS_L + BASIS_K {
                let d = u - BASIS_L;
                l5 + s * (d - 0.5 * d * d / BASIS_K)
            } else {
                l5 + 0.5 * s * BASIS_K
            }
        };
        val.copysign(w)
    }

    #[inline]
    fn f0(&self, w: f64) -> f64 {
        let u = w.abs();
        if u <= BASIS_L {
            let u2 = u * u;
            (u2 * u2 * u2) / 6.0
        } else {
            let l2 = BASIS_L * BASIS_L;
            let l4 = l2 * l2;
            let l5 = l4 * BASIS_L;
            let l6 = l4 * l2;
            let s = 5.0 * l4;
            let f0_l = l6 / 6.0;
            if u < BASIS_L + BASIS_K {
                let d = u - BASIS_L;
                f0_l + l5 * d + s * (0.5 * d * d - (d * d * d) / (6.0 * BASIS_K))
            } else {
                let k = BASIS_K;
                let f0_lk = f0_l + l5 * k + s * (0.5 * k * k - (k * k * k) / (6.0 * k));
                let decke = l5 + 0.5 * s * k;
                f0_lk + decke * (u - BASIS_L - k)
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Fluss-Vor-/Nachfilter & Nyquist-Kerbe (Muster aus `eq/charakter.rs`)
// ---------------------------------------------------------------------------

/// Filter erster Ordnung `(1 + s/ωz) / (1 + s/ωp) · pegel` und sein exakter Kehrwert.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlussGlied {
    b0: f64,
    inv_b0: f64,
    b1: f64,
    a1: f64,
    aktiv: bool,
}

impl FlussGlied {
    pub const DURCHLASS: FlussGlied = FlussGlied { b0: 1.0, inv_b0: 1.0, b1: 0.0, a1: 0.0, aktiv: false };

    pub fn neu(pol_hz: f64, null_hz: f64, pegel: f64, abtastrate: f64) -> FlussGlied {
        let ecke = |hz: f64| 1.0 / (PI * hz.clamp(1.0, 0.49 * abtastrate) / abtastrate).tan();
        let (cz, cp) = (ecke(null_hz), ecke(pol_hz));
        let b0 = pegel * (1.0 + cz) / (1.0 + cp);
        FlussGlied {
            b0,
            inv_b0: 1.0 / b0,
            b1: pegel * (1.0 - cz) / (1.0 + cp),
            a1: (1.0 - cp) / (1.0 + cp),
            aktiv: true,
        }
    }

    /// Tiefen-Shelf zur Übertrager-Fluss-Vorbetonung: unter `eck_hz` um `db` angehoben,
    /// bei 1 kHz exakt `1,0`. Bei `|db| < 0,01` ein kostenloser Durchlass.
    pub fn tiefen_shelf(eck_hz: f64, db: f64, abtastrate: f64) -> FlussGlied {
        if db.abs() < 0.01 || eck_hz <= 1.0 {
            return FlussGlied::DURCHLASS;
        }
        let g = 10f64.powf(db.clamp(-12.0, 12.0) / 20.0);
        let roh = FlussGlied::neu(eck_hz, eck_hz * g, g, abtastrate);
        FlussGlied::neu(eck_hz, eck_hz * g, g / roh.betrag(1000.0, abtastrate), abtastrate)
    }

    pub fn betrag(&self, hz: f64, abtastrate: f64) -> f64 {
        let (sin, cos) = (2.0 * PI * hz / abtastrate).sin_cos();
        (((self.b0 + self.b1 * cos).powi(2) + (self.b1 * sin).powi(2))
            / ((1.0 + self.a1 * cos).powi(2) + (self.a1 * sin).powi(2)))
        .sqrt()
    }

    #[inline(always)]
    pub fn vor(&self, z: &mut (f64, f64), x: f64) -> f64 {
        if !self.aktiv {
            return x;
        }
        let y = self.b0 * x + self.b1 * z.0 - self.a1 * z.1;
        *z = (x, y);
        y
    }

    #[inline(always)]
    pub fn zurueck(&self, z: &mut (f64, f64), x: f64) -> f64 {
        if !self.aktiv {
            return x;
        }
        let y = (x + self.a1 * z.0 - self.b1 * z.1) * self.inv_b0;
        *z = (x, y);
        y
    }
}

/// Kerbe zweiter Ordnung auf der Nyquist-Frequenz der Basisrate (bei 4×-Überabtastung: `fs_4x / 8`).
#[derive(Clone, Copy, Debug)]
pub struct NyquistKerbe {
    b0: f64,
    b1: f64,
    a2: f64,
}

impl NyquistKerbe {
    pub fn neu(guete: f64) -> NyquistKerbe {
        let k = (PI / 8.0).tan();
        let norm = 1.0 / (1.0 + k / guete + k * k);
        NyquistKerbe {
            b0: (1.0 + k * k) * norm,
            b1: 2.0 * (k * k - 1.0) * norm,
            a2: (1.0 - k / guete + k * k) * norm,
        }
    }

    #[inline(always)]
    pub fn schritt(&self, z: &mut (f64, f64), x: f64) -> f64 {
        let y = self.b0 * x + z.0;
        z.0 = self.b1 * (x - y) + z.1;
        z.1 = self.b0 * x - self.a2 * y;
        y
    }
}

/// Zielparameter für einen Rechenschritt der [`RoehrenStufe`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RoehrenParam {
    /// Anteil der 2. Harmonischen (gerade, Röhrentriode/Asymmetrie; 0,03 ≈ −30 dBc)
    pub h2: f64,
    /// Anteil der 3. Harmonischen (ungerade, Übertrager/VCA/FET; 0,01 = −40 dBc)
    pub h3: f64,
    /// Anteil der 5. Harmonischen (ungerade; 0,005 = −46 dBc)
    pub h5: f64,
    /// Eingangspegel-Einfluss `0..=1`: `0` = rein hüllkurvennormiert, `1` = wächst proportional
    /// zum Eingangspegel (heißes Anfahren wärmt auf, leise Stellen bleiben sauberer).
    pub pegel_einfluss: f64,
}

impl RoehrenParam {
    #[inline(always)]
    pub fn aktiv(&self) -> bool {
        self.h2 > 0.0 || self.h3 > 0.0 || self.h5 > 0.0
    }
}

/// Ein Kanal der gemeinsamen 4×-überabgetasteten Röhren- & Übertrager-Sättigungsstufe (ADAA1).
#[derive(Clone, Copy, Debug)]
pub struct RoehrenStufe {
    abtastrate: f64,
    hoch: Hoch4,
    runter: Runter4,
    kerbe: NyquistKerbe,
    kerbe_vor: (f64, f64),
    kerbe_nach: (f64, f64),
    fluss: FlussGlied,
    fluss_hz: f64,
    fluss_db: f64,
    fluss_vor: (f64, f64),
    fluss_rueck: (f64, f64),
    adaa2: Adaa1,
    adaa3: Adaa1,
    adaa5: Adaa1,
    mittel_w: ZweiPunktMittel,
    /// 1-Pol-DC-Blocker im 4×-Pfad für das T2-Glied
    dc_r: f64,
    dc_x1: f64,
    dc_y1: f64,
    /// 1-Pol-Oberton-Roll-Off im 4×-Pfad
    lp_hz: f64,
    lp_a: f64,
    lp_z: f64,
    /// Spitzenhüllkurve und lokale Leistung des Eingangssignals (Basisrate)
    huelle: f64,
    a_huelle: f64,
    leistung: f64,
    a_leistung: f64,
    /// Lokale Leistung nach dem Fluss-Vorfilter (4×-Rate) für exakte T3/T5-Grundtonkompensation
    leistung_v: f64,
    a_leistung_v: f64,
    nachlauf: u32,
}

impl RoehrenStufe {
    pub fn neu(abtastrate: f64) -> RoehrenStufe {
        let sr = abtastrate.max(1.0);
        let sr4 = 4.0 * sr;
        RoehrenStufe {
            abtastrate: sr,
            hoch: Hoch4::neu(),
            runter: Runter4::neu(),
            kerbe: NyquistKerbe::neu(3.0),
            kerbe_vor: (0.0, 0.0),
            kerbe_nach: (0.0, 0.0),
            fluss: FlussGlied::DURCHLASS,
            fluss_hz: 0.0,
            fluss_db: 0.0,
            fluss_vor: (0.0, 0.0),
            fluss_rueck: (0.0, 0.0),
            adaa2: Adaa1::default(),
            adaa3: Adaa1::default(),
            adaa5: Adaa1::default(),
            mittel_w: ZweiPunktMittel::default(),
            dc_r: (-2.0 * PI * DC_BLOCKER_HZ / sr4).exp(),
            dc_x1: 0.0,
            dc_y1: 0.0,
            lp_hz: 0.0,
            lp_a: 0.0,
            lp_z: 0.0,
            huelle: 0.0,
            a_huelle: koeff(HUELLE_RELEASE_S, sr),
            leistung: 0.0,
            a_leistung: koeff(LEISTUNG_S, sr),
            leistung_v: 0.0,
            a_leistung_v: koeff(LEISTUNG_S, sr4),
            nachlauf: 0,
        }
    }

    /// Übertrager-Bass-Fluss (`fluss_hz`, `fluss_db`) und seidigen Oberton-Roll-Off
    /// (`hoehen_daempfung_hz`, `<= 0` = aus) konfigurieren. Reserviert keinen Speicher.
    pub fn konfigurieren(&mut self, fluss_hz: f64, fluss_db: f64, hoehen_daempfung_hz: f64) {
        let sr4 = 4.0 * self.abtastrate;
        if (fluss_hz - self.fluss_hz).abs() > 1e-6 || (fluss_db - self.fluss_db).abs() > 1e-6 {
            self.fluss_hz = fluss_hz;
            self.fluss_db = fluss_db;
            self.fluss = FlussGlied::tiefen_shelf(fluss_hz, fluss_db, sr4);
        }
        if (hoehen_daempfung_hz - self.lp_hz).abs() > 1e-6 {
            self.lp_hz = hoehen_daempfung_hz;
            self.lp_a = if hoehen_daempfung_hz > 20.0 && hoehen_daempfung_hz < 0.45 * sr4 {
                (-2.0 * PI * hoehen_daempfung_hz / sr4).exp()
            } else {
                0.0
            };
        }
    }

    /// Rechnet den harmonischen Zusatz für das Sample `x`.
    /// Bei `param` inaktiv und leerem Nachlauf exakt `0.0`. Stille bleibt immer exakt `0.0`.
    #[inline(always)]
    pub fn schritt(&mut self, x: f64, param: RoehrenParam) -> f64 {
        if param.aktiv() {
            self.nachlauf = NACHLAUF;
        } else if self.nachlauf == 0 {
            self.huelle = x.abs().max(self.a_huelle * self.huelle);
            self.leistung = self.a_leistung * self.leistung + (1.0 - self.a_leistung) * x * x;
            return 0.0;
        } else {
            self.nachlauf -= 1;
            if self.nachlauf == 0 {
                self.zuruecksetzen_filter();
                self.huelle = x.abs().max(self.a_huelle * self.huelle);
                self.leistung = self.a_leistung * self.leistung + (1.0 - self.a_leistung) * x * x;
                return 0.0;
            }
        }

        // Echte Stille: sobald die Hüllkurve leer ist und kein Filter mehr schwingt, exakt 0.0
        if self.huelle == 0.0 && x == 0.0 && self.dc_y1 == 0.0 && self.lp_z == 0.0 && self.fluss_rueck == (0.0, 0.0) && self.kerbe_nach == (0.0, 0.0) {
            return 0.0;
        }

        let u = self.hoch.schritt(x);
        // Spitzenhüllkurve auf dem 4×-überabgetasteten Signal: verhindert Schwebung (Inter-Sample-Ripple)
        // bei hohen Frequenzen (z. B. 7–15 kHz) und drückt Aliasing weit unter −95 dBc!
        let u_spitze = x.abs().max(u[0].abs()).max(u[1].abs()).max(u[2].abs()).max(u[3].abs());
        self.huelle = u_spitze.max(self.a_huelle * self.huelle);
        self.leistung = self.a_leistung * self.leistung + (1.0 - self.a_leistung) * x * x;

        let e = self.huelle.max(1.0e-9);
        let kehr = 1.0 / e;
        let pe = param.pegel_einfluss.clamp(0.0, 1.0);
        // Eingangspegel-Einfluss: bei -6 dBFS (e = 0.5) exakt 1.0; heißes Anfahren steigert
        // H2 linear und H3/H5 überlinear; leise Passagen klingen sauberer.
        let p_lin = if pe > 0.0 {
            let norm = (e / PEGEL_BEZUG).clamp(0.0, 2.5);
            (1.0 - pe) + pe * norm
        } else {
            1.0
        };
        let h2_eff = param.h2 * p_lin;
        let h3_eff = param.h3 * (1.0 + (p_lin * p_lin - 1.0) * 0.55).max(0.0);
        let h5_eff = param.h5 * (1.0 + (p_lin * p_lin - 1.0) * 0.70).max(0.0);

        let mut out4 = [0.0; 4];
        let a_lv = self.a_leistung_v;
        let b_lv = 1.0 - a_lv;
        let dc_r = self.dc_r;
        let lp_a = self.lp_a;
        let lp_b = 1.0 - lp_a;

        for i in 0..4 {
            let s = self.kerbe.schritt(&mut self.kerbe_vor, u[i]);
            let v = self.fluss.vor(&mut self.fluss_vor, s);
            self.leistung_v = a_lv * self.leistung_v + b_lv * v * v;
            let w = (v * kehr).clamp(-6.0, 6.0);
            let r2 = (2.0 * self.leistung_v * kehr * kehr).clamp(0.0, 4.0);

            let wm = self.mittel_w.schritt(w);
            let q2 = self.adaa2.schritt(&BasisQuadrat, w);
            let q3 = self.adaa3.schritt(&BasisKubisch, w);
            let q5 = self.adaa5.schritt(&BasisFuenf, w);

            // Echtes T2-Glied mit 1-Pol-DC-Blocker im 4×-Pfad (mit `e * h2_eff` skaliert,
            // sodass bei Stille sofort exakt 0 am Eingang liegt und der DC-Blocker zügig abklingt).
            let t2_roh = -2.0 * e * h2_eff * q2;
            let t2 = t2_roh - self.dc_x1 + dc_r * self.dc_y1;
            self.dc_x1 = t2_roh;
            self.dc_y1 = t2;

            // T3 & T5 mit exakter Grundton-Kompensation gegen `wm` (0,5-Sample-ADAA1-Abgleich)
            let t3 = 4.0 * q3 - 3.0 * r2 * wm;
            let t5 = 16.0 * q5 - 20.0 * r2 * q3 + 5.0 * r2 * r2 * wm;

            let zusatz = t2 + e * (-h3_eff * t3 + h5_eff * t5);

            // Seidiger Oberton-Roll-Off + Fluss-Rückfilter + Ausgangs-Nyquist-Kerbe
            let gedaempft = if lp_a > 0.0 {
                self.lp_z = lp_b * zusatz + lp_a * self.lp_z;
                self.lp_z
            } else {
                zusatz
            };
            let rueck = self.fluss.zurueck(&mut self.fluss_rueck, gedaempft);
            out4[i] = self.kerbe.schritt(&mut self.kerbe_nach, rueck);
        }

        self.runter.schritt(out4)
    }

    #[inline(always)]
    pub fn laeuft(&self) -> bool {
        self.nachlauf > 0
    }

    fn zuruecksetzen_filter(&mut self) {
        self.hoch.zuruecksetzen();
        self.runter.zuruecksetzen();
        self.kerbe_vor = (0.0, 0.0);
        self.kerbe_nach = (0.0, 0.0);
        self.fluss_vor = (0.0, 0.0);
        self.fluss_rueck = (0.0, 0.0);
        self.adaa2.zuruecksetzen();
        self.adaa3.zuruecksetzen();
        self.adaa5.zuruecksetzen();
        self.mittel_w.zuruecksetzen();
        self.dc_x1 = 0.0;
        self.dc_y1 = 0.0;
        self.lp_z = 0.0;
        self.leistung_v = 0.0;
    }

    pub fn zuruecksetzen(&mut self) {
        self.zuruecksetzen_filter();
        self.huelle = 0.0;
        self.leistung = 0.0;
        self.nachlauf = 0;
    }

    pub fn beruhigen(&mut self) {
        self.hoch.beruhigen();
        self.runter.beruhigen();
        // Schwelle 1e-12 (−240 dBFS, 96 dB unter 24-Bit): verhindert ewiges Ausklingen unterhalb
        // jeder Hörbarkeit, sodass Stille zügig auf exakt 0.0 einrastet.
        let klein = |z: &mut (f64, f64)| {
            if z.0.abs() < 1.0e-12 && z.1.abs() < 1.0e-12 {
                *z = (0.0, 0.0);
            }
        };
        klein(&mut self.kerbe_vor);
        klein(&mut self.kerbe_nach);
        klein(&mut self.fluss_vor);
        klein(&mut self.fluss_rueck);
        if self.dc_x1.abs() < 1.0e-12 && self.dc_y1.abs() < 1.0e-12 {
            self.dc_x1 = 0.0;
            self.dc_y1 = 0.0;
        }
        if self.lp_z.abs() < 1.0e-12 {
            self.lp_z = 0.0;
        }
        if self.huelle < 1.0e-12 {
            self.huelle = 0.0;
        }
        if self.leistung < 1.0e-24 {
            self.leistung = 0.0;
        }
        if self.leistung_v < 1.0e-24 {
            self.leistung_v = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustfft::{FftPlanner, num_complex::Complex};
    use std::f64::consts::TAU;

    const SR: f64 = 48_000.0;

    fn spektrum(x: &[f64]) -> Vec<f64> {
        let n = x.len();
        let mut buf: Vec<Complex<f64>> = x.iter().map(|v| Complex::new(*v, 0.0)).collect();
        FftPlanner::new().plan_fft_forward(n).process(&mut buf);
        buf[..n / 2].iter().map(|c| c.norm() * 2.0 / n as f64).collect()
    }

    #[test]
    fn adaa_monombasis_stammfunktionen_sind_exakt_und_stetig() {
        let pruefen = |k: &dyn Kennlinie, name: &str| {
            assert_eq!(k.f(0.0), 0.0, "{name}");
            assert_eq!(k.f0(0.0), 0.0, "{name}");
            let d = 1e-5;
            for i in -500..=500 {
                let w = i as f64 * 0.01;
                let abl = (k.f0(w + d) - k.f0(w - d)) / (2.0 * d);
                assert!((abl - k.f(w)).abs() < 1e-3 * (1.0 + k.f(w).abs()), "{name} bei w={w}: {abl} vs {}", k.f(w));
            }
            assert!(k.f(1000.0).is_finite() && k.f(1000.0).abs() < 5000.0, "{name}: begrenzt");
        };
        pruefen(&BasisQuadrat, "Quadrat");
        pruefen(&BasisKubisch, "Kubisch");
        pruefen(&BasisFuenf, "Fuenf");
    }

    #[test]
    fn roehrenstufe_trifft_h2_h3_h5_bassfluss_pegel_aliasing_und_stille() {
        let n = 16_384usize;
        let messen = |hz_ziel: f64, amp: f64, fluss_db: f64, param: RoehrenParam| -> (f64, f64, f64, f64, f64) {
            let mut k = (hz_ziel * n as f64 / SR).round() as usize;
            if k % 2 == 0 {
                k += 1;
            }
            let f = k as f64 * SR / n as f64;
            let mut s = RoehrenStufe::neu(SR);
            s.konfigurieren(260.0, fluss_db, 11_000.0);
            let mut y = Vec::with_capacity(n);
            for i in 0..(4 * n) {
                let x = amp * (TAU * f * i as f64 / SR).sin();
                let aus = x + s.schritt(x, param);
                if i >= 3 * n {
                    y.push(aus);
                }
            }
            let sp = spektrum(&y);
            let grund = sp[k];
            let db = |v: f64| 20.0 * (v / grund.max(1e-20)).max(1e-12).log10();
            let h2 = if 2 * k < sp.len() { db(sp[2 * k]) } else { -200.0 };
            let h3 = if 3 * k < sp.len() { db(sp[3 * k]) } else { -200.0 };
            let h5 = if 5 * k < sp.len() { db(sp[5 * k]) } else { -200.0 };
            let bis = (20_000.0 * n as f64 / SR) as usize;
            let fremd = sp[1..bis]
                .iter()
                .enumerate()
                .filter(|(idx, _)| (idx + 1) % k != 0)
                .map(|(_, a)| a * a)
                .sum::<f64>()
                .sqrt();
            (20.0 * (grund / amp).log10(), h2, h3, h5, db(fremd))
        };

        // 1. H2-dominante Röhre (Opto-Geist) @ 1 kHz, −12 dBFS (amp = 0.25 = PEGEL_BEZUG)
        let opto = RoehrenParam { h2: 0.032, h3: 0.008, h5: 0.002, pegel_einfluss: 0.5 };
        let (dg, h2, h3, h5, fremd) = messen(1000.0, 0.25, 4.5, opto);
        assert!(dg.abs() < 0.05, "Grundwelle unverändert: {dg:.3} dB");
        assert!((h2 - (-29.9)).abs() < 1.5, "H2={h2:.1} dBc");
        assert!((h3 - (-41.9)).abs() < 2.0, "H3={h3:.1} dBc");
        assert!(h2 > h3 + 9.0, "H2 deutlich dominant: H2={h2:.1}, H3={h3:.1}");
        assert!(h5 < h3 - 6.0, "H5={h5:.1}");
        assert!(fremd < -85.0, "Aliasing/Fremd @ 1 kHz: {fremd:.1} dBc");

        // 2. Bass-Fluss: 100 Hz erzeugt ≥ +3 dB mehr Klirr als 1 kHz!
        let (_, h2_100, h3_100, _, _) = messen(100.0, 0.25, 4.5, opto);
        assert!(h2_100 > h2 + 3.0 && h3_100 > h3 + 4.0, "Bass-Fluss: 100 Hz H2={h2_100:.1}/H3={h3_100:.1} vs 1 kHz H2={h2:.1}/H3={h3:.1}");

        // 3. Eingangspegel-Einfluss: heißes Anfahren (−3 dBFS) wärmt spürbar stärker als −24 dBFS
        let (_, h2_heiss, _, _, _) = messen(1000.0, 0.707, 4.5, opto);
        let (_, h2_leise, _, _, _) = messen(1000.0, 0.0625, 4.5, opto);
        assert!(h2_heiss > h2_leise + 5.0, "Pegel-Einfluss: heiß={h2_heiss:.1} dBc vs leise={h2_leise:.1} dBc");

        // 4. Hoher Ton (7 kHz): Aliasing < −85 dBc
        let (_, _, _, _, fremd_hi) = messen(7000.0, 0.25, 4.5, opto);
        assert!(fremd_hi < -85.0, "Aliasing @ 7 kHz: {fremd_hi:.1} dBc");

        // 5. Stille bleibt exakt 0.0
        let mut s = RoehrenStufe::neu(SR);
        s.konfigurieren(260.0, 4.5, 11_000.0);
        for _ in 0..4800 {
            assert_eq!(s.schritt(0.0, opto), 0.0);
        }
    }
}
