//! Phasenteiler: zwei Allpass-Ketten, deren Ausgänge über ein breites Band um 90° gegeneinander
//! verschoben sind. Daraus die **Hüllkurve** eines Signals: `√(I² + Q²)`.
//!
//! Wozu: Der Betrag eines Tons schwankt mit seiner Schwingung zwischen 0 und der Spitze. Ein
//! Regler, der dem Betrag folgt, moduliert den Ton mit sich selbst (Klirr). Die Hüllkurve eines
//! eingeschwungenen Tons ist dagegen konstant gleich seiner Spitze. Der Limiter füllt damit in
//! den sauberen Stilen die Lücken zwischen den Halbwellen.
//!
//! ## Entwurf (B)
//! Ein elliptisches Polyphasen-Halbband `H(z) = ½ (A0(z²) + z⁻¹ A1(z²))` lässt die Frequenzen
//! unter fs/4 durch und sperrt die darüber. Dreht man es um fs/4 (`z → −j z`), lässt es nur
//! noch positive Frequenzen durch: `½ (A0'(z²) + j z⁻¹ A1'(z²))`. Seine beiden reellen Zweige
//! sind dann ein Hilbert-Paar; die Sperrdämpfung des Halbbands ist die Genauigkeit der 90°
//! (Ansari, „IIR Discrete-Time Hilbert Transformers“, IEEE ASSP 1987; dieselben Koeffizienten
//! wie [`Halbband`]). Jeder Abschnitt ist `y[n] = a · (x[n] + y[n − 2]) − x[n − 2]`.
//!
//! Das Übergangsband des Halbbands liegt nach dem Drehen bei 0 Hz und bei fs/2: Unter
//! [`Phasenteiler::untere_grenze`] und knapp unter fs/2 stimmen die 90° nicht mehr.
//!
//! ## Eigenschaften
//! * Keine Latenz, aber eine frequenzabhängige Laufzeit (tiefe Töne laufen länger). Die
//!   Hüllkurve eines Einsatzes kommt deshalb bei tiefen Tönen etwas später als der Einsatz
//!   selbst. Wer keine Spitze verpassen darf, nimmt zusätzlich den Betrag des Signals.
//! * Für Signale mit Sprüngen (Rechteck) liegt die Hüllkurve über der Spitze des Signals
//!   (die Hilbert-Transformierte eines Sprungs hat eine Spitze). Der Limiter begrenzt sie
//!   deshalb mit der zuletzt gemessenen Spitze.
//!
//! ## Echtzeit
//! Keine Speicherreservierung, zwölf Abschnitte erster Ordnung in z² je Sample.
use super::ueberabtastung::{Halbband, MAX_KOEFF};

/// Phasenteiler für einen Kanal.
#[derive(Clone, Copy, Debug)]
pub struct Phasenteiler {
    h: Halbband,
    /// je Abschnitt: x[n − 1], x[n − 2], y[n − 1], y[n − 2]
    x1: [f64; MAX_KOEFF],
    x2: [f64; MAX_KOEFF],
    y1: [f64; MAX_KOEFF],
    y2: [f64; MAX_KOEFF],
    /// Verzögerung um ein Sample im zweiten Zweig
    q_alt: f64,
    untere_grenze: f64,
}

impl Phasenteiler {
    /// `untere_grenze_hz`: ab hier stimmen die 90° (darunter fällt die Genauigkeit ab).
    pub fn neu(untere_grenze_hz: f64, abtastrate: f64) -> Phasenteiler {
        let fs = abtastrate.max(1000.0);
        let grenze = untere_grenze_hz.clamp(1.0, fs * 0.2);
        Phasenteiler { h: Halbband::neu(MAX_KOEFF, 2.0 * grenze / fs), x1: [0.0; MAX_KOEFF], x2: [0.0; MAX_KOEFF], y1: [0.0; MAX_KOEFF], y2: [0.0; MAX_KOEFF], q_alt: 0.0, untere_grenze: grenze }
    }

    pub fn untere_grenze(&self) -> f64 {
        self.untere_grenze
    }

    /// Sperrdämpfung des Halbbands in dB (negativ): So genau sind die 90° in der Mitte des Bands.
    pub fn genauigkeit_db(&self, abtastrate: f64) -> f64 {
        let u = 2.0 * self.untere_grenze / abtastrate;
        let mut schlecht = f64::MIN;
        let mut f = 0.25 + u / 2.0;
        while f <= 0.5 {
            schlecht = schlecht.max(self.h.betrag_db(f));
            f += 0.001;
        }
        schlecht
    }

    /// Ein Sample → (I, Q).
    #[inline]
    pub fn schritt(&mut self, x: f64) -> (f64, f64) {
        let k = self.h.koeffizienten();
        let mut s = [x, x];
        for (i, &a) in k.iter().enumerate() {
            let z = i & 1;
            let y = a * (s[z] + self.y2[i]) - self.x2[i];
            self.x2[i] = self.x1[i];
            self.x1[i] = s[z];
            self.y2[i] = self.y1[i];
            self.y1[i] = y;
            s[z] = y;
        }
        let q = self.q_alt;
        self.q_alt = s[1];
        (s[0], q)
    }

    /// Ein Sample → Hüllkurve `√(I² + Q²)`.
    #[inline]
    pub fn huellkurve(&mut self, x: f64) -> f64 {
        let (i, q) = self.schritt(x);
        (i * i + q * q).sqrt()
    }

    pub fn zuruecksetzen(&mut self) {
        self.x1 = [0.0; MAX_KOEFF];
        self.x2 = [0.0; MAX_KOEFF];
        self.y1 = [0.0; MAX_KOEFF];
        self.y2 = [0.0; MAX_KOEFF];
        self.q_alt = 0.0;
    }

    /// Reste unterhalb der Hörbarkeit löschen (Schutz vor Denormalen ohne FTZ/DAZ).
    pub fn beruhigen(&mut self) {
        for v in self.x1.iter_mut().chain(self.x2.iter_mut()).chain(self.y1.iter_mut()).chain(self.y2.iter_mut()) {
            if v.abs() < 1.0e-30 {
                *v = 0.0;
            }
        }
    }

    #[inline]
    pub fn still(&self) -> bool {
        self.q_alt.abs() < 1.0e-18
            && self.x1.iter().all(|v| v.abs() < 1.0e-18)
            && self.x2.iter().all(|v| v.abs() < 1.0e-18)
            && self.y1.iter().all(|v| v.abs() < 1.0e-18)
            && self.y2.iter().all(|v| v.abs() < 1.0e-18)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    #[test]
    fn huellkurve_eines_tons_ist_seine_spitze() {
        for fs in [44_100.0, 48_000.0, 96_000.0] {
            let mut p = Phasenteiler::neu(40.0, fs);
            eprintln!("{fs} Hz: Genauigkeit {:.1} dB", p.genauigkeit_db(fs));
            assert!(p.genauigkeit_db(fs) < -50.0);
            for hz in [40.0, 50.0, 100.0, 1000.0, 5000.0, 15_000.0, 20_000.0] {
                p.zuruecksetzen();
                let n = (fs * 1.5) as usize;
                let (mut lo, mut hi) = (f64::MAX, 0.0f64);
                for i in 0..n {
                    let e = p.huellkurve(0.5 * (TAU * hz / fs * i as f64).sin());
                    if i > n / 2 {
                        lo = lo.min(e);
                        hi = hi.max(e);
                    }
                }
                let welle = 20.0 * (hi / lo).log10();
                assert!((20.0 * (0.5 * (hi + lo) / 0.5).log10()).abs() < 0.03, "{fs} / {hz} Hz: Mittel {} … {}", lo, hi);
                assert!(welle < 0.05, "{fs} / {hz} Hz: Welligkeit {welle} dB");
            }
        }
    }

    #[test]
    fn unter_der_grenze_wird_es_ungenau_und_stille_bleibt_stille() {
        let fs = 48_000.0;
        let mut p = Phasenteiler::neu(40.0, fs);
        let (mut lo, mut hi) = (f64::MAX, 0.0f64);
        for i in 0..(fs as usize * 4) {
            let e = p.huellkurve((TAU * 5.0 / fs * i as f64).sin());
            if i > fs as usize * 2 {
                lo = lo.min(e);
                hi = hi.max(e);
            }
        }
        assert!(hi / lo > 1.05, "bei 5 Hz schwankt die Hüllkurve: {lo} … {hi}");
        let mut p = Phasenteiler::neu(40.0, fs);
        p.huellkurve(1.0);
        let mut letzter = 1.0;
        for _ in 0..(fs as usize * 3) {
            letzter = p.huellkurve(0.0);
        }
        assert!(letzter < 1e-6, "Ausklang {letzter}");
    }

    #[test]
    fn einsatz_eines_tons_kommt_zuegig() {
        // 1 kHz setzt ein: Nach 2 ms liegt die Hüllkurve über 85 % der Spitze
        let fs = 48_000.0;
        let mut p = Phasenteiler::neu(40.0, fs);
        let mut nach = 0.0;
        for i in 0..96 {
            nach = p.huellkurve((TAU * 1000.0 / fs * i as f64).sin());
        }
        assert!(nach > 0.85, "nach 2 ms: {nach}");
    }
}
