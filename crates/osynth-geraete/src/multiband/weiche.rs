//! Modus „Minimal“: klassische Frequenzweiche aus minimalphasigen Filtern.
//!
//! Das Signal läuft von unten nach oben durch die Kanten. Jede Kante teilt in Tief- und
//! Hochpass ([`Kante::pass`]); der Tiefpass ist der Bereich unter der Kante, der Hochpass läuft
//! weiter. Damit sich alle Bereiche wieder zu einem Allpass ergänzen, muss ein tieferer Bereich
//! die Phase aller höheren Kanten bekommen: Die laufende Summe geht durch den Allpass der
//! nächsten Kante ([`Kante::allpass`]), bevor deren Bereich dazukommt (B: Linkwitz-Riley-Weichen
//! mit Phasenausgleich; so auch am Vorbild gemessen (M): Betrag der Summe 0,000 dB, Phase je
//! Kante −180° je 12 dB/Okt bei geradem `m`).
//!
//! ```text
//! Rest = Eingang
//! je Kante e:  Tief_e = TP_e(Rest);  Rest = ± HP_e(Rest)
//! Summe = Gain_0 · Tief_0
//! je Kante e ≥ 1:  Summe = AP_e(Summe) + Gain_e · Tief_e
//! Ausgang = Summe + Gain_n · Rest
//! ```
//!
//! Die Gains greifen vor den Allpässen; für feste Gains ist das dasselbe wie dahinter.
use super::filter::{Kante, Koeff, MAX_JE_KANTE, SvfStereo};

/// Höchstzahl Kanten (sechs Bänder mit Lücken dazwischen)
pub const MAX_KANTEN: usize = 12;

/// Eine Kante der Weiche: Flanke und Eckfrequenz.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KantenPlan {
    pub kante: Kante,
    pub hz: f64,
}

#[derive(Clone, Copy, Debug)]
struct Lauf {
    kante: Kante,
    n_pass: usize,
    n_ap: usize,
    tp: [SvfStereo; MAX_JE_KANTE],
    hp: [SvfStereo; MAX_JE_KANTE],
    ap: [SvfStereo; MAX_JE_KANTE],
    vz: f64,
}

impl Lauf {
    fn neu() -> Lauf {
        let s = [SvfStereo::neu(); MAX_JE_KANTE];
        Lauf { kante: Kante { m: 4.0 }, n_pass: 0, n_ap: 0, tp: s, hp: s, ap: s, vz: 1.0 }
    }
}

#[inline(always)]
fn kette(svf: &mut [SvfStereo], x: [f64; 2]) -> [f64; 2] {
    let mut v = x;
    for s in svf {
        v = s.schritt(v);
    }
    v
}

/// Die Weiche mit Zustand für zwei Kanäle. Reserviert nichts.
#[derive(Clone, Debug)]
pub struct Weiche {
    kanten: [Lauf; MAX_KANTEN],
    n: usize,
}

impl Default for Weiche {
    fn default() -> Self {
        Weiche::neu()
    }
}

impl Weiche {
    pub fn neu() -> Weiche {
        Weiche { kanten: [Lauf::neu(); MAX_KANTEN], n: 0 }
    }

    pub fn kanten(&self) -> usize {
        self.n
    }

    /// Hat die Weiche dieselben Kanten (Zahl und Flanken) wie `plan`? Dann genügt es, die
    /// Frequenzen gleiten zu lassen.
    pub fn gleich_gebaut(&self, plan: &[KantenPlan]) -> bool {
        self.n == plan.len() && self.kanten.iter().zip(plan).all(|(l, p)| l.kante.gleiche_weiche(p.kante))
    }

    /// Kanten setzen. Bei gleichem Bau gleiten die Koeffizienten in `schritte` Samples
    /// (0 = sofort); sonst wird neu gebaut und der Zustand gelöscht.
    pub fn setzen(&mut self, plan: &[KantenPlan], abtastrate: f64, schritte: u32) {
        let gleich = self.gleich_gebaut(plan);
        let schritte = if gleich { schritte } else { 0 };
        self.n = plan.len().min(MAX_KANTEN);
        let mut k = [Koeff::DURCHLASS; MAX_JE_KANTE];
        for (l, p) in self.kanten.iter_mut().zip(plan) {
            if !gleich {
                *l = Lauf::neu();
            }
            l.kante = p.kante;
            l.vz = p.kante.hochpass_vorzeichen();
            l.n_pass = p.kante.pass(false, p.hz, abtastrate, &mut k);
            for (s, c) in l.tp.iter_mut().zip(&k[..l.n_pass]) {
                s.ziel(c, schritte);
            }
            p.kante.pass(true, p.hz, abtastrate, &mut k);
            for (s, c) in l.hp.iter_mut().zip(&k[..l.n_pass]) {
                s.ziel(c, schritte);
            }
            l.n_ap = p.kante.allpass(p.hz, abtastrate, &mut k);
            for (s, c) in l.ap.iter_mut().zip(&k[..l.n_ap]) {
                s.ziel(c, schritte);
            }
        }
    }

    /// Ein Stereo-Sample. `gain(bereich, signal)` liefert das Signal des Bereichs mit seinem
    /// Gain; Bereich 0 liegt unter der ersten Kante, Bereich `n` über der letzten.
    #[inline]
    pub fn schritt(&mut self, x: [f64; 2], mut gain: impl FnMut(usize, [f64; 2]) -> [f64; 2]) -> [f64; 2] {
        if self.n == 0 {
            return gain(0, x);
        }
        let mut rest = x;
        let mut summe = [0.0; 2];
        for (e, l) in self.kanten[..self.n].iter_mut().enumerate() {
            let tief = kette(&mut l.tp[..l.n_pass], rest);
            let hoch = kette(&mut l.hp[..l.n_pass], rest);
            rest = [l.vz * hoch[0], l.vz * hoch[1]];
            if e > 0 {
                summe = kette(&mut l.ap[..l.n_ap], summe);
            }
            let b = gain(e, tief);
            summe = [summe[0] + b[0], summe[1] + b[1]];
        }
        let b = gain(self.n, rest);
        [summe[0] + b[0], summe[1] + b[1]]
    }

    pub fn zuruecksetzen(&mut self) {
        for l in self.kanten.iter_mut() {
            for s in l.tp.iter_mut().chain(&mut l.hp).chain(&mut l.ap) {
                s.zuruecksetzen();
            }
        }
    }

    pub fn still(&self) -> bool {
        self.kanten[..self.n].iter().all(|l| l.tp[..l.n_pass].iter().chain(&l.hp[..l.n_pass]).chain(&l.ap[..l.n_ap]).all(SvfStereo::still))
    }

    pub fn gleitet(&self) -> bool {
        self.kanten[..self.n].iter().any(|l| l.tp[..l.n_pass].iter().chain(&l.hp[..l.n_pass]).chain(&l.ap[..l.n_ap]).any(SvfStereo::gleitet))
    }

    pub fn kaputt(&self) -> bool {
        self.kanten[..self.n].iter().any(|l| l.tp.iter().chain(&l.hp).chain(&l.ap).any(SvfStereo::kaputt))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    /// Betrag und Phase bei `f` aus der Antwort auf einen Sinus (eingeschwungen).
    fn messen(w: &mut Weiche, f: f64, fs: f64, gains: &[f64]) -> (f64, f64) {
        w.zuruecksetzen();
        let n = (fs * 0.6) as usize;
        let (mut re, mut im) = (0.0, 0.0);
        let periode = (fs / f).round().max(4.0);
        let f = fs / periode;
        let ab = n - (periode as usize) * 20;
        for i in 0..n {
            let ph = 2.0 * PI * f * i as f64 / fs;
            let y = w.schritt([ph.sin(), 0.0], |b, s| [gains[b] * s[0], gains[b] * s[1]])[0];
            if i >= ab {
                re += y * ph.sin();
                im += y * ph.cos();
            }
        }
        let m = (n - ab) as f64 / 2.0;
        ((re * re + im * im).sqrt() / m, im.atan2(re))
    }

    #[test]
    fn summe_ist_ein_allpass_bei_jeder_flanke() {
        let fs = 48_000.0;
        for m in 1..=8u8 {
            let plan = [KantenPlan { kante: Kante { m: m as f64 }, hz: 200.0 }, KantenPlan { kante: Kante { m: m as f64 }, hz: 2000.0 }];
            let mut w = Weiche::neu();
            w.setzen(&plan, fs, 0);
            for f in [50.0, 150.0, 200.0, 300.0, 640.0, 1500.0, 2000.0, 3000.0, 12_000.0] {
                let (b, _) = messen(&mut w, f, fs, &[1.0, 1.0, 1.0]);
                assert!((20.0 * b.log10()).abs() < 0.001, "m {m} bei {f} Hz: {} dB", 20.0 * b.log10());
            }
        }
        // gemischte Flanken und viele Kanten
        let plan: Vec<KantenPlan> = [(1.0, 80.0), (4.0, 250.0), (3.0, 500.0), (8.0, 1000.0), (2.0, 3000.0), (5.5, 5000.0), (6.0, 9000.0), (7.0, 12_000.0)].iter().map(|&(m, hz)| KantenPlan { kante: Kante { m }, hz }).collect();
        let mut w = Weiche::neu();
        w.setzen(&plan, fs, 0);
        let gains = [1.0; 9];
        for f in [40.0, 80.0, 160.0, 250.0, 700.0, 1000.0, 4000.0, 9000.0, 16_000.0] {
            let (b, _) = messen(&mut w, f, fs, &gains);
            assert!((20.0 * b.log10()).abs() < 0.002, "bei {f} Hz: {} dB", 20.0 * b.log10());
        }
    }

    #[test]
    fn bandgain_wirkt_wie_gemessen() {
        // 24 dB/Okt, Band 200–2000 Hz um 12 dB gesenkt: 1 + (g − 1)·H·T (M am Vorbild)
        let fs = 192_000.0;
        let plan = [KantenPlan { kante: Kante { m: 4.0 }, hz: 200.0 }, KantenPlan { kante: Kante { m: 4.0 }, hz: 2000.0 }];
        let mut w = Weiche::neu();
        w.setzen(&plan, fs, 0);
        let g = 10f64.powf(-12.0 / 20.0);
        for (f, soll_db) in [(100.0, -0.39), (200.0, -4.07), (400.0, -10.56), (632.0, -11.50), (2000.0, -4.07), (4000.0, -0.39)] {
            let (b, _) = messen(&mut w, f, fs, &[1.0, g, 1.0]);
            assert!((20.0 * b.log10() - soll_db).abs() < 0.03, "bei {f} Hz: {} statt {soll_db}", 20.0 * b.log10());
        }
        // 6 dB/Okt: Mitte des Bands −9,93 dB (M)
        let plan = [KantenPlan { kante: Kante { m: 1.0 }, hz: 200.0 }, KantenPlan { kante: Kante { m: 1.0 }, hz: 2000.0 }];
        w.setzen(&plan, fs, 0);
        let (b, _) = messen(&mut w, 632.0, fs, &[1.0, g, 1.0]);
        assert!((20.0 * b.log10() + 9.93).abs() < 0.03, "{}", 20.0 * b.log10());
        // ohne Kante: der Gain des einzigen Bereichs
        let mut leer = Weiche::neu();
        assert_eq!(leer.schritt([1.0, 2.0], |_, s| [0.5 * s[0], 0.5 * s[1]]), [0.5, 1.0]);
    }

    #[test]
    fn frequenz_gleitet_ohne_neubau() {
        let fs = 48_000.0;
        let mut w = Weiche::neu();
        let plan = [KantenPlan { kante: Kante { m: 4.0 }, hz: 500.0 }];
        w.setzen(&plan, fs, 0);
        assert!(w.gleich_gebaut(&[KantenPlan { kante: Kante { m: 4.0 }, hz: 900.0 }]));
        assert!(!w.gleich_gebaut(&[KantenPlan { kante: Kante { m: 2.0 }, hz: 500.0 }]));
        // während des Gleitens bleibt die Summe frei von Sprüngen
        let mut vor = 0.0;
        for i in 0..4000 {
            if i == 1000 {
                w.setzen(&[KantenPlan { kante: Kante { m: 4.0 }, hz: 900.0 }], fs, 480);
            }
            let x = (2.0 * PI * 700.0 * i as f64 / fs).sin();
            let y = w.schritt([x, x], |_, s| s)[0];
            assert!((y - vor).abs() < 0.12, "Sprung bei {i}: {vor} → {y}");
            vor = y;
        }
        assert!(!w.kaputt());
    }
}
