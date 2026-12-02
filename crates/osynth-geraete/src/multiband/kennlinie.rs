//! Statische Kennlinie und Reglerwege der Zeiten eines Bands.
//!
//! Alles hier ist am Vorbild gemessen (`docs/messungen/messplatz/mb-multiband/bericht.md`,
//! Abschnitt „Kennlinie“ und „Zeitverhalten“) und als Formel nachgebildet. Kennzeichnung:
//! (M) gemessen, (A) angenommen, (B) belegt.
//!
//! ## Zwei Familien
//! `d` ist der Pegel am Detektor über der Schwelle in dB, `R` der Bereich (Betrag), das Ergebnis
//! die Pegeländerung des Bands in dB mit dem Vorzeichen des Bereichs.
//!
//! * **Über der Schwelle** (Kompression mit negativem Bereich, Expansion mit positivem):
//!   Steigung `s = 1 − 1/Ratio` (M), quadratisches Knie der Breite `K` mittig um die Schwelle
//!   (M, Giannoulis/Massberg/Reiss 2012 Gl. 4), und ein zweites Knie, das die Kurve weich in den
//!   Bereich führt: mittig um `d = R/s`, Breite `(12 + 0,6·K)/s` (M bei 4:1 und 100:1 für K = 0
//!   und bei 4:1 für K = 12, 24, 36; (A) für andere Ratios).
//! * **Unter der Schwelle** (Kompression mit positivem Bereich, Expansion mit negativem): Die
//!   Änderung wächst linear mit dem Abstand zur Schwelle und erreicht den vollen Bereich nach
//!   `T = 36/(Ratio − 1)` dB (M bei 1,25:1, 4:1, 100:1). Das Knie beginnt **an** der Schwelle
//!   und ist `K` breit (M bei K = 24); am Ende rundet ein Knie der Breite `K/3` ab (M).
//!
//! Das Knie wirkt höchstens mit 30 dB (M: 36 dB und 48 dB ergeben dieselbe Kurve wie 30 dB).
use osynth_modell::MbArt;

/// Wirksame Obergrenze des Knies in dB (M)
pub const KNIE_WIRKSAM_MAX: f64 = 30.0;
/// Breite des Knies am Bereichsende ohne Knie am Regler, in dB Pegeländerung (M)
pub const BEREICHSKNIE_DB: f64 = 12.0;
/// Zuwachs dieses Knies je dB Knie am Regler (M bei 4:1)
pub const BEREICHSKNIE_JE_KNIE: f64 = 0.6;
/// Unter der Schwelle ist der volle Bereich nach `SPANNE_DB / (Ratio − 1)` dB erreicht (M)
pub const SPANNE_DB: f64 = 36.0;

/// Integral einer Rampe von 0 auf 1 über die Breite `w`, mittig um `d = 0`: 0 links davon,
/// `d` rechts davon, dazwischen quadratisch.
#[inline]
fn knie_mittig(d: f64, w: f64) -> f64 {
    if w <= 1.0e-9 {
        return d.max(0.0);
    }
    if 2.0 * d <= -w {
        0.0
    } else if 2.0 * d >= w {
        d
    } else {
        let u = d + 0.5 * w;
        u * u / (2.0 * w)
    }
}

/// Dasselbe mit einer Rampe, die bei `e = 0` beginnt: 0 für `e ≤ 0`, quadratisch bis `w`,
/// danach `e − w/2`.
#[inline]
fn knie_ab_null(e: f64, w: f64) -> f64 {
    if e <= 0.0 {
        0.0
    } else if w <= 1.0e-9 {
        e
    } else if e < w {
        e * e / (2.0 * w)
    } else {
        e - 0.5 * w
    }
}

/// Die Größen der Kennlinie eines Bands. `Copy`, ohne Speicherreservierung.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kennlinie {
    pub art: MbArt,
    /// dBFS
    pub schwelle: f64,
    /// dB mit Vorzeichen
    pub bereich: f64,
    pub ratio: f64,
    /// dB
    pub knie: f64,
}

impl Kennlinie {
    /// Arbeitet das Band über der Schwelle (sonst darunter)?
    #[inline]
    pub fn ueber_schwelle(&self) -> bool {
        (self.art == MbArt::Kompression) == (self.bereich < 0.0)
    }

    /// Pegeländerung des Bands in dB (mit Vorzeichen des Bereichs) beim Pegel `pegel_db` am
    /// Detektor. Betrag höchstens `|bereich|`.
    #[inline]
    pub fn gain_db(&self, pegel_db: f64) -> f64 {
        let r = self.bereich.abs();
        let ratio = self.ratio.max(1.0);
        if r <= 1.0e-9 || ratio <= 1.0 + 1.0e-9 {
            return 0.0;
        }
        let k = self.knie.clamp(0.0, KNIE_WIRKSAM_MAX);
        let d = pegel_db - self.schwelle;
        let betrag = if self.ueber_schwelle() {
            let s = 1.0 - 1.0 / ratio;
            let d_r = r / s;
            // das Knie am Bereichsende darf nicht vor dem Knie an der Schwelle beginnen
            let w = ((BEREICHSKNIE_DB + BEREICHSKNIE_JE_KNIE * k) / s).min(2.0 * d_r + k);
            s * (knie_mittig(d, k) - knie_mittig(d - d_r, w))
        } else {
            let t = SPANNE_DB / (ratio - 1.0);
            let m = r / t;
            let e = -d;
            m * (knie_ab_null(e, k) - knie_mittig(e - (t + 0.5 * k), k / 3.0))
        };
        betrag.clamp(0.0, r).copysign(self.bereich)
    }
}

/// Stützpunkte `(Regler 0…1, Zeit in ms)`, dazwischen logarithmisch.
fn weg(punkte: &[(f64, f64)], n: f64) -> f64 {
    let n = n.clamp(0.0, 1.0);
    for i in 1..punkte.len() {
        if n <= punkte[i].0 {
            let (a, b) = (punkte[i - 1], punkte[i]);
            let t = (n - a.0) / (b.0 - a.0);
            return a.1 * (b.1 / a.1).powf(t);
        }
    }
    punkte[punkte.len() - 1].1
}

/// Attack: Zeitkonstante (63 %) in ms über dem Regler (M: Sprung −36 → −6 dBFS, 4:1; ab 35 %
/// ein einzelner Pol, darunter begrenzt die Auflösung der Messung auf rund 0,2 ms).
pub const ATTACK_WEG: [(f64, f64); 7] = [(0.0, 0.1), (0.1, 0.2), (0.2, 0.5), (0.35, 3.9), (0.5, 16.0), (0.75, 80.0), (1.0, 252.0)];
/// Release: zwei Pole hintereinander, `(Regler, erster Pol ms)` (M: Verlauf nach dem Rücksprung)
pub const RELEASE_WEG_1: [(f64, f64); 7] = [(0.0, 112.0), (0.1, 115.0), (0.2, 121.0), (0.35, 122.0), (0.5, 213.0), (0.75, 580.0), (1.0, 2341.0)];
/// Release: zweiter Pol (M; bei 0 % ist er nicht messbar, (A) 0,5 ms)
pub const RELEASE_WEG_2: [(f64, f64); 7] = [(0.0, 0.5), (0.1, 3.0), (0.2, 41.0), (0.35, 122.0), (0.5, 120.0), (0.75, 250.0), (1.0, 600.0)];
/// Der Attack ist nie schneller als dieser Anteil einer Periode der Bandmitte (M: 3,7 ms im
/// Band 30–200 Hz gegenüber 0,15 ms im Band 3–20 kHz bei 0 %; (A) die Formel. Bandfilter und
/// Hüllkurve des Detektors brauchen selbst rund eine halbe Periode der unteren Bandgrenze).
pub const ATTACK_PERIODEN_MIN: f64 = 0.1;

/// Zeitkonstante des Attack in Sekunden. `mitte_hz`: geometrische Mitte des Bereichs, auf den
/// das Band hört.
pub fn attack_s(regler: f64, mitte_hz: f64) -> f64 {
    (0.001 * weg(&ATTACK_WEG, regler)).max(ATTACK_PERIODEN_MIN / mitte_hz.max(1.0))
}

/// Die beiden Zeitkonstanten des Release in Sekunden.
pub fn release_s(regler: f64) -> (f64, f64) {
    (0.001 * weg(&RELEASE_WEG_1, regler), 0.001 * weg(&RELEASE_WEG_2, regler))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn k(art: MbArt, bereich: f64, ratio: f64, knie: f64) -> Kennlinie {
        Kennlinie { art, schwelle: -30.0, bereich, ratio, knie }
    }

    /// Messwerte des Vorbilds (Bandgain in dB über `d`), siehe Bericht.
    fn pruefen(c: Kennlinie, punkte: &[(f64, f64)], toleranz: f64) {
        for &(d, soll) in punkte {
            let ist = c.gain_db(-30.0 + d);
            assert!((ist - soll).abs() <= toleranz, "{c:?} bei d = {d}: {ist:.3} statt {soll:.3}");
        }
    }

    #[test]
    fn abwaerts_kompression_wie_gemessen() {
        // hartes Knie, 4:1, Bereich −30: 0,75 dB je dB (M)
        pruefen(k(MbArt::Kompression, -30.0, 4.0, 0.0), &[(-2.54, 0.0), (1.46, -1.10), (9.46, -7.11), (19.46, -14.62)], 0.03);
        // Bereich −12: weich in die Grenze (M)
        pruefen(
            k(MbArt::Kompression, -12.0, 4.0, 0.0),
            &[(9.46, -7.06), (11.46, -8.33), (13.46, -9.41), (15.46, -10.31), (17.46, -11.02), (19.46, -11.54), (21.46, -11.87), (25.46, -12.0)],
            0.04,
        );
        // Bereich −6: das Knie beginnt schon an der Schwelle (M)
        pruefen(k(MbArt::Kompression, -6.0, 4.0, 0.0), &[(1.46, -1.05), (3.46, -2.32), (5.46, -3.41), (9.46, -5.01), (13.46, -5.86), (17.46, -6.0)], 0.03);
        // 100:1 (M)
        pruefen(k(MbArt::Kompression, -12.0, 100.0, 0.0), &[(1.46, -1.47), (5.46, -5.48), (9.46, -8.98), (13.46, -11.16), (17.46, -12.0)], 0.1);
        // Knie 12 und 24 dB um die Schwelle (M)
        pruefen(k(MbArt::Kompression, -30.0, 4.0, 12.0), &[(-4.54, -0.07), (-0.54, -0.94), (3.46, -2.81), (7.46, -5.61)], 0.03);
        pruefen(k(MbArt::Kompression, -30.0, 4.0, 24.0), &[(-8.54, -0.19), (-2.54, -1.40), (3.46, -3.74), (11.46, -8.62), (17.46, -13.12)], 0.03);
        // Knie 36 dB wirkt wie 30 dB (M)
        pruefen(k(MbArt::Kompression, -30.0, 4.0, 36.0), &[(-12.54, -0.08), (-6.54, -0.90), (-0.54, -2.62), (5.46, -5.24), (13.46, -10.15)], 0.05);
        assert_eq!(k(MbArt::Kompression, -30.0, 4.0, 48.0).gain_db(-25.0), k(MbArt::Kompression, -30.0, 4.0, 30.0).gain_db(-25.0));
        // Knie 24 dB mit Bereich −12 (M); hier weicht die Formel am stärksten ab
        pruefen(k(MbArt::Kompression, -12.0, 4.0, 24.0), &[(-6.54, -0.42), (-0.54, -1.86), (5.46, -4.10), (11.46, -6.79), (17.46, -9.24), (23.46, -10.92), (29.46, -11.83)], 0.2);
    }

    #[test]
    fn aufwaerts_expansion_spiegelt_die_kompression() {
        pruefen(k(MbArt::Expansion, 12.0, 4.0, 0.0), &[(1.46, 1.10), (9.46, 7.06), (15.46, 10.30), (23.46, 12.0)], 0.04);
        for d in [-10.0, 0.0, 5.0, 20.0, 40.0] {
            let a = k(MbArt::Expansion, 12.0, 4.0, 6.0).gain_db(-30.0 + d);
            let b = k(MbArt::Kompression, -12.0, 4.0, 6.0).gain_db(-30.0 + d);
            assert!((a + b).abs() < 1e-12);
        }
    }

    #[test]
    fn unter_der_schwelle_wie_gemessen() {
        // Expansion abwärts, 4:1: voller Bereich 12 dB unter der Schwelle, hart (M)
        pruefen(k(MbArt::Expansion, -12.0, 4.0, 0.0), &[(1.46, 0.0), (-0.54, -0.53), (-6.54, -6.54), (-10.54, -10.54), (-12.54, -12.0), (-30.0, -12.0)], 0.03);
        pruefen(k(MbArt::Expansion, -30.0, 4.0, 0.0), &[(-0.54, -1.33), (-2.54, -6.33), (-6.54, -16.35)], 0.05);
        // 1,25:1: 144 dB bis zum vollen Bereich (M)
        pruefen(k(MbArt::Expansion, -30.0, 1.25, 0.0), &[(-10.54, -2.20), (-20.54, -4.28), (-30.54, -6.37)], 0.03);
        // Kompression aufwärts (M)
        pruefen(k(MbArt::Kompression, 12.0, 4.0, 0.0), &[(-2.54, 2.53), (-8.54, 8.53), (-14.54, 12.0)], 0.03);
        pruefen(k(MbArt::Kompression, 6.0, 4.0, 0.0), &[(-2.54, 1.27), (-10.54, 5.27), (-14.54, 6.0)], 0.03);
        // Knie 24 dB: beginnt an der Schwelle, rundet am Ende mit 8 dB ab (M)
        pruefen(
            k(MbArt::Kompression, 12.0, 4.0, 24.0),
            &[(-2.54, 0.13), (-8.54, 1.52), (-14.54, 4.40), (-18.54, 7.16), (-22.54, 10.17), (-24.54, 11.25), (-26.54, 11.87), (-28.54, 12.0)],
            0.12,
        );
    }

    #[test]
    fn stetig_monoton_und_begrenzt() {
        for art in [MbArt::Kompression, MbArt::Expansion] {
            for bereich in [-30.0, -12.0, -3.0, -0.5, 0.0, 0.5, 6.0, 30.0] {
                for ratio in [1.0, 1.1, 2.0, 4.0, 100.0] {
                    for knie in [0.0, 6.0, 24.0, 48.0] {
                        let c = Kennlinie { art, schwelle: -24.0, bereich, ratio, knie };
                        let mut vor = c.gain_db(-120.0);
                        let ueber = c.ueber_schwelle();
                        for i in 1..=2600 {
                            let g = c.gain_db(-120.0 + 0.05 * i as f64);
                            assert!(g.is_finite() && g.abs() <= bereich.abs() + 1e-9, "{c:?}: {g}");
                            assert!(g == 0.0 || g.signum() == bereich.signum(), "{c:?}: Vorzeichen {g}");
                            // Betrag wächst über der Schwelle mit dem Pegel, darunter fällt er
                            let dv = g.abs() - vor.abs();
                            assert!(if ueber { dv >= -1e-9 } else { dv <= 1e-9 }, "{c:?}: nicht monoton bei {i}");
                            // kein Sprung: höchstens 100:1 steil (unter der Schwelle bis Bereich/Spanne)
                            assert!(dv.abs() <= 0.05 * (bereich.abs() * (ratio - 1.0) / SPANNE_DB).max(1.0) + 1e-9, "{c:?}: Sprung {dv}");
                            vor = g;
                        }
                    }
                }
            }
        }
        // Bereich 0 und Ratio 1: nichts
        assert_eq!(k(MbArt::Kompression, 0.0, 4.0, 12.0).gain_db(0.0), 0.0);
        assert_eq!(k(MbArt::Kompression, -12.0, 1.0, 12.0).gain_db(0.0), 0.0);
    }

    #[test]
    fn zeiten_wie_gemessen() {
        assert!((attack_s(0.5, 632.0) - 0.016).abs() < 1e-9);
        assert!((attack_s(1.0, 632.0) - 0.252).abs() < 1e-9);
        assert!((attack_s(0.75, 632.0) - 0.080).abs() < 1e-9);
        // tiefe Bänder: nicht schneller als ein Drittel der Periode
        assert!((attack_s(0.0, 77.0) - 0.1 / 77.0).abs() < 1e-12);
        let (a, b) = release_s(0.2);
        assert!((a - 0.121).abs() < 1e-9 && (b - 0.041).abs() < 1e-9);
        // monoton über den Reglerweg
        let mut vor = 0.0;
        for i in 0..=100 {
            let t = attack_s(i as f64 / 100.0, 5000.0);
            assert!(t >= vor);
            vor = t;
        }
    }
}
