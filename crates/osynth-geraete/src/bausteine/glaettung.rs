//! Parameter-Glättung ohne Zipper: Ein Regler springt, der Klang gleitet.
//!
//! * [`Rampe`]: linear in einer festen Zeit zum Ziel. Kommt genau an und ruht dann (wichtig,
//!   damit ein Filter nach der Fahrt nicht ewig neu berechnet wird). Für lineare Größen und für
//!   Größen in dB.
//! * [`LogRampe`]: dasselbe im Logarithmus, für Frequenzen und Güten (gleitet in gleichen
//!   Tonschritten statt in gleichen Hz).
//! * [`Einpol`]: exponentiell (einpoliger Tiefpass), für Größen, die einem laufenden Ziel
//!   nachlaufen sollen. Rastet ein, sobald der Abstand unhörbar ist.
//!
//! Die Glätter kennen keine Blöcke: `weiter()` ist ein Schritt. Wer nur alle `n` Samples einen
//! neuen Wert braucht (Koeffizienten im Takt), legt die Rampe mit der Schrittrate
//! `abtastrate / n` an. Alle haben `einrasten()` (sofort am Ziel).

/// dB → linearer Faktor (bitgleich zu `10^(db/20)` für EQ-Referenzprüfsummen).
#[inline]
pub fn db_zu_faktor(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// dB → linearer Faktor über `exp(db * ln(10)/20)` (2–3× schneller als `powf`, 64-Bit-genau auf ~1e-15).
#[inline]
pub fn db_zu_faktor_schnell(db: f64) -> f64 {
    const LN10_DURCH_20: f64 = std::f64::consts::LN_10 / 20.0;
    (db * LN10_DURCH_20).exp()
}

/// `2^x` über `exp(x * ln(2))` (2–3× schneller als `powf`, 64-Bit-genau auf ~1e-15).
#[inline]
pub fn exp2_schnell(x: f64) -> f64 {
    (x * std::f64::consts::LN_2).exp()
}

/// linearer Faktor → dB (−600 dB für 0)
#[inline]
pub fn faktor_zu_db(faktor: f64) -> f64 {
    20.0 * faktor.abs().max(1e-30).log10()
}

/// Lineare Rampe: von jedem neuen Ziel aus in einer festen Zahl Schritte dorthin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rampe {
    wert: f64,
    ziel: f64,
    schritt: f64,
    rest: u32,
    dauer: u32,
}

impl Rampe {
    /// `dauer_s`: Zeit einer Fahrt in Sekunden; `rate`: Aufrufe von [`Rampe::weiter`] je Sekunde.
    pub fn neu(wert: f64, dauer_s: f64, rate: f64) -> Rampe {
        Rampe { wert, ziel: wert, schritt: 0.0, rest: 0, dauer: (dauer_s * rate).round().max(1.0) as u32 }
    }

    /// Rampe mit einer festen Zahl Schritte je Fahrt.
    pub fn mit_schritten(wert: f64, schritte: u32) -> Rampe {
        Rampe { wert, ziel: wert, schritt: 0.0, rest: 0, dauer: schritte.max(1) }
    }

    /// Neues Ziel: Die Fahrt beginnt beim jetzigen Wert und dauert die volle Zeit.
    pub fn ziel(&mut self, ziel: f64) {
        if ziel == self.ziel || !ziel.is_finite() {
            return;
        }
        self.ziel = ziel;
        self.rest = self.dauer;
        self.schritt = (ziel - self.wert) / self.dauer as f64;
    }

    /// Sofort am Ziel.
    pub fn einrasten(&mut self) {
        self.wert = self.ziel;
        self.rest = 0;
    }

    /// Wert und Ziel sofort setzen.
    pub fn setzen(&mut self, wert: f64) {
        self.wert = wert;
        self.ziel = wert;
        self.rest = 0;
    }

    /// Einen Schritt weiter; liefert den neuen Wert.
    #[inline]
    pub fn weiter(&mut self) -> f64 {
        if self.rest > 0 {
            self.rest -= 1;
            if self.rest == 0 {
                self.wert = self.ziel;
            } else {
                self.wert += self.schritt;
            }
        }
        self.wert
    }

    #[inline]
    pub fn wert(&self) -> f64 {
        self.wert
    }

    pub fn ziel_wert(&self) -> f64 {
        self.ziel
    }

    /// Ist die Rampe noch unterwegs?
    #[inline]
    pub fn laeuft(&self) -> bool {
        self.rest > 0
    }
}

/// Rampe im Logarithmus für positive Größen (Hz, Güte).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogRampe {
    log: Rampe,
    wert: f64,
}

impl LogRampe {
    pub fn neu(wert: f64, dauer_s: f64, rate: f64) -> LogRampe {
        let wert = wert.max(1e-30);
        LogRampe { log: Rampe::neu(wert.ln(), dauer_s, rate), wert }
    }

    pub fn ziel(&mut self, ziel: f64) {
        if ziel.is_finite() && ziel > 0.0 {
            self.log.ziel(ziel.ln());
        }
    }

    pub fn einrasten(&mut self) {
        self.log.einrasten();
        self.wert = self.log.wert().exp();
    }

    #[inline]
    pub fn weiter(&mut self) -> f64 {
        if self.log.laeuft() {
            self.wert = self.log.weiter().exp();
        }
        self.wert
    }

    #[inline]
    pub fn wert(&self) -> f64 {
        self.wert
    }

    pub fn ziel_wert(&self) -> f64 {
        self.log.ziel_wert().exp()
    }

    #[inline]
    pub fn laeuft(&self) -> bool {
        self.log.laeuft()
    }
}

/// Einpolige Glättung: `wert += (ziel − wert)·a`. Nach der Zeitkonstante sind 63 % des Wegs
/// zurückgelegt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Einpol {
    wert: f64,
    ziel: f64,
    a: f64,
    /// Abstand, unter dem der Wert auf das Ziel einrastet
    schwelle: f64,
}

impl Einpol {
    /// `zeit_s`: Zeitkonstante; `rate`: Aufrufe von [`Einpol::weiter`] je Sekunde; `schwelle`:
    /// Abstand zum Ziel, unter dem der Wert einrastet (z. B. 1e-4 dB).
    pub fn neu(wert: f64, zeit_s: f64, rate: f64, schwelle: f64) -> Einpol {
        Einpol { wert, ziel: wert, a: Einpol::koeffizient(zeit_s, rate), schwelle: schwelle.abs() }
    }

    /// Koeffizient `a` für eine Zeitkonstante in Sekunden bei `rate` Schritten je Sekunde.
    #[inline]
    pub fn koeffizient(zeit_s: f64, rate: f64) -> f64 {
        if zeit_s * rate <= 1e-9 { 1.0 } else { -(-1.0 / (zeit_s * rate)).exp_m1() }
    }

    pub fn zeit(&mut self, zeit_s: f64, rate: f64) {
        self.a = Einpol::koeffizient(zeit_s, rate);
    }

    pub fn ziel(&mut self, ziel: f64) {
        if ziel.is_finite() {
            self.ziel = ziel;
        }
    }

    pub fn einrasten(&mut self) {
        self.wert = self.ziel;
    }

    #[inline]
    pub fn weiter(&mut self) -> f64 {
        let d = self.ziel - self.wert;
        if d != 0.0 {
            if d.abs() <= self.schwelle {
                self.wert = self.ziel;
            } else {
                self.wert += d * self.a;
            }
        }
        self.wert
    }

    #[inline]
    pub fn wert(&self) -> f64 {
        self.wert
    }

    pub fn ziel_wert(&self) -> f64 {
        self.ziel
    }

    #[inline]
    pub fn laeuft(&self) -> bool {
        self.wert != self.ziel
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rampe_kommt_genau_an_und_ruht() {
        let mut r = Rampe::neu(0.0, 0.01, 48_000.0);
        assert!(!r.laeuft());
        r.ziel(1.0);
        let mut vor = 0.0;
        for i in 0..480 {
            let v = r.weiter();
            assert!(v > vor && v <= 1.0, "Schritt {i}: {vor} → {v}");
            // gleichmäßig: jeder Schritt 1/480
            assert!((v - vor - 1.0 / 480.0).abs() < 1e-12);
            vor = v;
        }
        assert_eq!(r.wert(), 1.0);
        assert!(!r.laeuft());
        assert_eq!(r.weiter(), 1.0);
        // neues Ziel mitten in der Fahrt: weiter ohne Sprung
        r.ziel(0.0);
        for _ in 0..100 {
            r.weiter();
        }
        let mitte = r.wert();
        r.ziel(2.0);
        assert!((r.weiter() - mitte).abs() < 2.0 / 480.0 + 1e-12);
        r.einrasten();
        assert_eq!(r.wert(), 2.0);
        // NaN wird nicht übernommen
        r.ziel(f64::NAN);
        assert_eq!(r.ziel_wert(), 2.0);
    }

    #[test]
    fn log_rampe_gleitet_in_gleichen_tonschritten() {
        let mut r = LogRampe::neu(100.0, 0.001, 48_000.0);
        r.ziel(1600.0);
        let mut vor = 100.0;
        let mut verhaeltnis = Vec::new();
        while r.laeuft() {
            let v = r.weiter();
            verhaeltnis.push(v / vor);
            vor = v;
        }
        assert_eq!(verhaeltnis.len(), 48);
        assert!((r.wert() - 1600.0).abs() < 1e-9);
        // vier Oktaven in 48 Schritten: jeder Schritt ein Halbton
        for v in &verhaeltnis {
            assert!((v - 2f64.powf(1.0 / 12.0)).abs() < 1e-9, "{v}");
        }
        r.ziel(-5.0);
        assert!(!r.laeuft(), "unzulässiges Ziel wird nicht übernommen");
    }

    #[test]
    fn einpol_erreicht_63_prozent_nach_der_zeitkonstante_und_rastet_ein() {
        let mut e = Einpol::neu(0.0, 0.010, 48_000.0, 1e-6);
        e.ziel(1.0);
        for _ in 0..480 {
            e.weiter();
        }
        assert!((e.wert() - (1.0 - (-1.0f64).exp())).abs() < 1e-3, "{}", e.wert());
        let mut schritte = 480;
        while e.laeuft() {
            e.weiter();
            schritte += 1;
            assert!(schritte < 48_000, "rastet nicht ein");
        }
        assert_eq!(e.wert(), 1.0);
        // Zeit 0: sofort
        let mut s = Einpol::neu(0.0, 0.0, 48_000.0, 0.0);
        s.ziel(3.0);
        assert_eq!(s.weiter(), 3.0);
    }

    #[test]
    fn db_und_faktor() {
        assert!((db_zu_faktor(6.0206) - 2.0).abs() < 1e-4);
        assert!((faktor_zu_db(0.5) + 6.0206).abs() < 1e-4);
        assert_eq!(db_zu_faktor(0.0), 1.0);
        assert!(faktor_zu_db(0.0) < -500.0);
    }
}
