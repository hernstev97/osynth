//! Statische Kennlinie: Schwelle, Ratio, Knie und Reduktionsgrenze je Schaltungstyp.
//!
//! Eine Rechnung für Klang **und** Anzeige: Der Rechenkern und [`super::kennlinie_db`] nutzen
//! dieselbe [`Kennlinie`], darum zeigt die Kurve in der Oberfläche, was der Kompressor mit
//! einem eingeschwungenen Signal tut.
//!
//! * Knie nach Giannoulis, Massberg, Reiss (JAES 2012, Gl. 4): quadratisch im dB-Bereich,
//!   je zur Hälfte unter und über der Schwelle, mit stetiger Steigung.
//! * Reduktionsgrenze: Jeder Typ kann höchstens eine bestimmte Pegelminderung (Messung Dritter
//!   am Vorbild); die Kennlinie läuft je nach Typ hart oder weich in diese Grenze.
//! * Für die Feedback-Typen gibt es dieselbe Kennlinie „von hinten“: [`Kennlinie::rueck`]
//!   liefert die Pegelminderung als Funktion des **geregelten** Pegels. Die Schleife
//!   `GR = rueck(x − GR)` hat genau [`Kennlinie::roh`] als Ruhelage, sodass auch diese Typen
//!   eingeschwungen auf der angezeigten Kurve liegen.
use super::schaltung::Schaltung;
use osynth_modell::{AutoGain, KompEinstellung};

/// Die Größen der Kennlinie, alle in dB (bis auf `steigung` und `weich`). Der Rechenkern
/// gleitet jede einzeln, damit Fahrten und Typwechsel nicht knacken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kennlinie {
    /// Schwelle in dBFS
    pub schwelle: f64,
    /// `1 − 1/R'` mit der wirksamen Ratio `R'`: Steigung der Pegelminderung über dem Knie
    pub steigung: f64,
    /// Kniebreite in dB
    pub knie: f64,
    /// Reduktionsgrenze in dB
    pub grenze: f64,
    /// Weichheit der Grenze (0 … 1), siehe [`super::schaltung::Grenze::weich`]
    pub weich: f64,
}

impl Kennlinie {
    /// Kennlinie zu Einstellungen (Typ, Schwelle, Ratio, Knie).
    pub fn aus(e: &KompEinstellung) -> Kennlinie {
        Kennlinie::aus_werten(Schaltung::von(e.typ), e.schwelle_db, e.ratio, e.knee)
    }

    pub fn aus_werten(s: &Schaltung, schwelle_db: f64, ratio: f64, knee: f64) -> Kennlinie {
        Kennlinie { schwelle: schwelle_db, steigung: s.steigung(ratio), knie: s.knie_db(knee, ratio), grenze: s.grenze_db(ratio), weich: s.grenze.weich }
    }

    /// Pegelminderung in dB (≥ 0) zum Pegel `x_db` am Detektor, **ohne** Reduktionsgrenze.
    #[inline]
    pub fn roh(&self, x_db: f64) -> f64 {
        let d = x_db - self.schwelle;
        let w = self.knie;
        if 2.0 * d <= -w {
            0.0
        } else if 2.0 * d < w {
            let u = d + 0.5 * w;
            self.steigung * u * u / (2.0 * w)
        } else {
            self.steigung * d
        }
    }

    /// Umkehrung von [`Kennlinie::roh`]: der Pegel am Detektor, der die Pegelminderung `gr`
    /// (> 0) ergibt. Für `gr <= 0` der Fuß des Knies (darunter wird nicht gemindert).
    #[inline]
    pub fn pegel_zu(&self, gr: f64) -> f64 {
        let (s, w) = (self.steigung, self.knie);
        if gr <= 0.0 || s <= 0.0 {
            return self.schwelle - 0.5 * w;
        }
        if gr < 0.5 * s * w {
            // im Knie: gr = s u² / (2 w)
            self.schwelle - 0.5 * w + (2.0 * w * gr / s).sqrt()
        } else {
            self.schwelle + gr / s
        }
    }

    /// Dieselbe Kennlinie als Funktion des **geregelten** Pegels `y_db = x_db − GR`
    /// (Feedback): die Pegelminderung, die im eingeschwungenen Zustand zu diesem Ausgangspegel
    /// gehört, ohne Reduktionsgrenze. Über dem Knie ist das `(R' − 1) · (y − Schwelle)`.
    #[inline]
    pub fn rueck(&self, y_db: f64) -> f64 {
        let (s, w) = (self.steigung, self.knie);
        if s <= 0.0 {
            return 0.0;
        }
        let v = y_db - self.schwelle + 0.5 * w;
        if v <= 0.0 {
            0.0
        } else if v < w * (1.0 - 0.5 * s) {
            // im Knie: v = u − a u² mit a = s / (2 w), gesucht ist gr = a u² = u − v
            let wurzel = (1.0 - 2.0 * s * v / w).max(0.0).sqrt();
            2.0 * v / (1.0 + wurzel) - v
        } else {
            (y_db - self.schwelle) * s / (1.0 - s)
        }
    }

    /// Reduktionsgrenze anwenden: `gr` (≥ 0) läuft hart (`weich = 0`) oder exponentiell in die
    /// Grenze. Unterhalb von `grenze · (1 − weich)` bleibt `gr` unverändert.
    #[inline]
    pub fn begrenzt(&self, gr: f64) -> f64 {
        let g = self.grenze;
        let fuss = g * (1.0 - self.weich);
        if gr <= fuss {
            return gr.max(0.0);
        }
        let spanne = g - fuss;
        if spanne <= 1.0e-9 {
            return g.max(0.0);
        }
        fuss + spanne * (1.0 - (-(gr - fuss) / spanne).exp())
    }

    /// Pegelminderung in dB (≥ 0) zum Pegel `x_db` am Detektor, mit Reduktionsgrenze.
    #[inline]
    pub fn minderung(&self, x_db: f64) -> f64 {
        self.begrenzt(self.roh(x_db))
    }
}

/// Auto Gain in dB: gleicht den Pegelverlust eines Signals am Bezugspegel aus.
///
/// Formel (belegt für den Bezug 0 dB durch das Handbuch von Logic 7, „T − T/R“; die Fassung
/// mit Bezugspegel ist eine Annahme, die alle drei veröffentlichten Rechenbeispiele trifft):
///
/// `G = max(0, Bezug − Schwelle) · (1 − 1/Ratio)`, Bezug 0 dB oder −12 dB.
///
/// Es zählen nur Schwelle und Ratio; das Signal und das Knie gehen nicht ein. **Annahme:**
/// Der Wert wird auf die Reduktionsgrenze des Typs begrenzt, weil die Formel sonst bei Typen
/// mit niedriger Grenze überkompensiert.
pub fn auto_gain_db(e: &KompEinstellung) -> f64 {
    let bezug = match e.auto_gain {
        AutoGain::Aus => return 0.0,
        AutoGain::NullDb => 0.0,
        AutoGain::Minus12Db => -12.0,
    };
    let roh = (bezug - e.schwelle_db).max(0.0) * (1.0 - 1.0 / e.ratio.max(1.0));
    roh.min(Schaltung::von(e.typ).grenze_db(e.ratio))
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::KompTyp;

    fn k(schwelle: f64, ratio: f64, knie: f64) -> Kennlinie {
        Kennlinie { schwelle, steigung: 1.0 - 1.0 / ratio, knie, grenze: 1.0e9, weich: 0.0 }
    }

    #[test]
    fn hartes_und_weiches_knie_nach_gmr12() {
        let h = k(-20.0, 4.0, 0.0);
        assert_eq!(h.roh(-30.0), 0.0);
        assert_eq!(h.roh(-20.0), 0.0);
        assert_eq!(h.roh(0.0), 15.0);
        // Handbuch-Beispiel: Schwelle −20, 4:1, Spitze −16 dB kommt mit −19 dB heraus
        assert_eq!(-16.0 - h.roh(-16.0), -19.0);
        let w = k(-20.0, 4.0, 10.0);
        assert_eq!(w.roh(-25.0), 0.0);
        assert!((w.roh(-20.0) - 0.75 * 25.0 / 20.0).abs() < 1e-12);
        assert!((w.roh(-15.0) - 0.75 * 5.0).abs() < 1e-12);
        assert_eq!(w.roh(0.0), 15.0);
        // stetig, Steigung stetig von 0 auf 1 − 1/R
        let mut vor = 0.0;
        for i in 0..=600 {
            let x = -30.0 + i as f64 * 0.05;
            let g = w.roh(x);
            assert!(g >= vor && g - vor <= 0.75 * 0.05 + 1e-12);
            vor = g;
        }
    }

    #[test]
    fn umkehrung_und_rueckwaertige_kennlinie_haben_dieselbe_ruhelage() {
        for (ratio, knie) in [(2.0, 0.0), (4.0, 10.0), (20.0, 30.0), (1.4, 6.0), (30.0, 0.0), (50.0, 12.0)] {
            let c = k(-24.0, ratio, knie);
            for i in 0..=1200 {
                let x = -60.0 + i as f64 * 0.05;
                let gr = c.roh(x);
                // rueck(x − gr) = gr: die Feedback-Schleife ruht auf der Vorwärts-Kennlinie
                assert!((c.rueck(x - gr) - gr).abs() < 1e-8 * (1.0 + gr), "R {ratio} W {knie} x {x}: {} gegen {gr}", c.rueck(x - gr));
                if gr > 1e-9 {
                    assert!((c.pegel_zu(gr) - x).abs() < 1e-6, "pegel_zu bei {x}: {}", c.pegel_zu(gr));
                }
            }
            // rueck ist stetig und steigt
            let mut vor = 0.0;
            for i in 0..=2400 {
                let y = -60.0 + i as f64 * 0.025;
                let g = c.rueck(y);
                assert!(g >= vor - 1e-12 && g - vor < 0.025 * (ratio - 1.0) + 1e-9, "rueck bei {y}: {vor} → {g}");
                vor = g;
            }
        }
        // Ratio 1: nichts
        let c = k(-20.0, 1.0, 10.0);
        assert_eq!(c.rueck(0.0), 0.0);
        assert_eq!(c.roh(0.0), 0.0);
    }

    #[test]
    fn grenze_hart_und_weich() {
        let mut c = Kennlinie { schwelle: -50.0, steigung: 0.9, knie: 0.0, grenze: 19.0, weich: 0.0 };
        assert_eq!(c.begrenzt(10.0), 10.0);
        assert_eq!(c.begrenzt(19.0), 19.0);
        assert_eq!(c.begrenzt(40.0), 19.0);
        assert_eq!(c.minderung(0.0), 19.0);
        c.weich = 0.5;
        assert_eq!(c.begrenzt(9.5), 9.5);
        let mut vor = 0.0;
        for i in 0..=1000 {
            let g = c.begrenzt(i as f64 * 0.1);
            assert!(g >= vor && g - vor <= 0.1 + 1e-12 && g <= 19.0, "weich bei {}: {g}", i as f64 * 0.1);
            vor = g;
        }
        assert!(c.begrenzt(100.0) > 18.99);
        // Grenze 0 (Ratio 1 bei ratioabhängiger Grenze): nichts
        c.grenze = 0.0;
        assert_eq!(c.begrenzt(5.0), 0.0);
    }

    #[test]
    fn auto_gain_trifft_die_veroeffentlichten_beispiele() {
        let mut e = KompEinstellung { schwelle_db: -10.0, ratio: 2.0, auto_gain: AutoGain::NullDb, ..Default::default() };
        assert!((auto_gain_db(&e) - 5.0).abs() < 1e-12, "0 dB, −10 dB, 2:1 → +5 dB");
        e = KompEinstellung { schwelle_db: -15.0, ratio: 3.0, auto_gain: AutoGain::Minus12Db, ..Default::default() };
        assert!((auto_gain_db(&e) - 2.0).abs() < 1e-12, "−12 dB, −15 dB, 3:1 → +2 dB");
        // Schwelle über dem Bezug: keine Kompensation
        e.schwelle_db = -6.0;
        assert_eq!(auto_gain_db(&e), 0.0);
        e.auto_gain = AutoGain::Aus;
        e.schwelle_db = -40.0;
        assert_eq!(auto_gain_db(&e), 0.0);
        // Logic 7: T − T/R (Betrag)
        e = KompEinstellung { schwelle_db: -24.0, ratio: 4.0, auto_gain: AutoGain::NullDb, ..Default::default() };
        assert!((auto_gain_db(&e) - 18.0).abs() < 1e-12);
        // begrenzt auf die Reduktionsgrenze des Typs
        e = KompEinstellung { typ: KompTyp::Pumpen, schwelle_db: -50.0, ratio: 30.0, auto_gain: AutoGain::NullDb, ..Default::default() };
        assert!((auto_gain_db(&e) - 50.0 * (1.0 - 1.0 / 30.0)).abs() < 1e-12);
        // begrenzt auf die Reduktionsgrenze des Stils (60 dB)
        e.auto_gain = AutoGain::NullDb;
        e.schwelle_db = -50.0;
        let mut f = e.clone();
        f.ratio = 30.0;
        assert!(auto_gain_db(&f) <= 60.0);
    }
}
