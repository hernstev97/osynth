//! Auslastung des Audio-Threads messen (OSY-90).
//!
//! Der Audio-Thread ruft je Block [`Lastmesser::block`] auf (keine Reservierung, keine Sperre,
//! nur Rechnen und Atomics). Die Steuerung liest [`LastAnzeige`].
//!
//! Für die Kopfzeile: ein **Mittelwert** über [`FENSTER_S`] (etwa drei neue Werte je Sekunde)
//! und eine **Spitze**, die [`HALTEN_S`] stehen bleibt. Vorher zeigte die Kopfzeile den
//! höchsten Block seit dem letzten Bild, also bei jedem Bild eine neue Zahl.
//!
//! Für die Diagnose, seit Start oder seit [`LastAnzeige::zuruecksetzen`]: Verteilung der
//! Rechenzeit je Block, Blöcke über der Blockdauer, verpasste Plugin-Blöcke und der Takt der
//! Aufrufe (kommt der Audio-Server zu spät, liegt die Störung vor OSYNTH).
use crate::gemeinsam::AtomicF32;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// Länge des Mittelwert-Fensters in Sekunden.
pub(crate) const FENSTER_S: f64 = 0.3;
/// So lange bleibt die Spitze stehen, Sekunden.
pub(crate) const HALTEN_S: f64 = 2.0;
/// Obergrenzen der Stufen der Verteilung, Prozent der Blockdauer; die letzte Stufe ist „darüber“.
pub const LAST_STUFEN: [f32; 14] = [1.0, 2.0, 3.0, 5.0, 7.0, 10.0, 15.0, 20.0, 30.0, 40.0, 50.0, 60.0, 80.0, 100.0];
/// Ein Aufruf gilt als verspätet, wenn er um mehr als diesen Anteil der Blockdauer zu spät kommt.
const TAKT_SPAET_ANTEIL: f64 = 0.5;

/// Was der Audio-Thread über seine Auslastung veröffentlicht.
#[derive(Debug, Default)]
pub(crate) struct LastAnzeige {
    /// Mittel über das letzte volle Fenster, Prozent der Blockdauer
    pub mittel: AtomicF32,
    /// gehaltene Spitze (höchster Block der letzten [`HALTEN_S`]), Prozent
    pub spitze: AtomicF32,
    /// gezählte Blöcke
    pub bloecke: AtomicU64,
    /// Summe der Rechenzeit, ns
    pub summe_ns: AtomicU64,
    /// Summe der Blockdauern, ns
    pub dauer_ns: AtomicU64,
    /// längste Rechenzeit eines Blocks, ns, und ihr Anteil an der Blockdauer
    pub max_ns: AtomicU64,
    pub max_prozent: AtomicF32,
    /// Blöcke, deren Rechnung länger dauerte als der Block selbst (hörbarer Aussetzer)
    pub ueberlast: AtomicU32,
    /// Plugin-Blöcke ohne Ergebnis: Das Plugin lief, war aber bis zur Frist nicht fertig (oder
    /// hing noch am vorigen Block). Diese Stufe der Spur fehlt für einen Block: hörbares Knacken.
    pub plugin_verpasst: AtomicU32,
    /// Verteilung der Auslastung je Block: Stufe i = bis `LAST_STUFEN[i]` Prozent, letzte = darüber
    pub verteilung: [AtomicU32; LAST_STUFEN.len() + 1],
    /// größte Verspätung eines Aufrufs gegenüber dem Takt (Abstand zum vorigen Aufruf minus
    /// Blockdauer), ns
    pub takt_max_ns: AtomicU64,
    /// Aufrufe, die um mehr als die halbe Blockdauer zu spät kamen
    pub takt_spaet: AtomicU32,
}

impl LastAnzeige {
    /// Diagnose-Zähler auf null (Mittel und Spitze der Kopfzeile bleiben). Von der Steuerung aus;
    /// zählt der Audio-Thread im selben Augenblick, geht höchstens ein Block verloren.
    pub fn zuruecksetzen(&self) {
        self.bloecke.store(0, Ordering::Relaxed);
        self.summe_ns.store(0, Ordering::Relaxed);
        self.dauer_ns.store(0, Ordering::Relaxed);
        self.max_ns.store(0, Ordering::Relaxed);
        self.max_prozent.setzen(0.0);
        self.ueberlast.store(0, Ordering::Relaxed);
        self.plugin_verpasst.store(0, Ordering::Relaxed);
        for v in &self.verteilung {
            v.store(0, Ordering::Relaxed);
        }
        self.takt_max_ns.store(0, Ordering::Relaxed);
        self.takt_spaet.store(0, Ordering::Relaxed);
    }

    pub fn bericht(&self) -> crate::Last {
        let dauer = self.dauer_ns.load(Ordering::Relaxed);
        crate::Last {
            bloecke: self.bloecke.load(Ordering::Relaxed),
            mittel_prozent: if dauer > 0 { (self.summe_ns.load(Ordering::Relaxed) as f64 / dauer as f64 * 100.0) as f32 } else { 0.0 },
            max_prozent: self.max_prozent.lesen(),
            max_ms: self.max_ns.load(Ordering::Relaxed) as f32 / 1e6,
            ueberlast: self.ueberlast.load(Ordering::Relaxed),
            plugin_verpasst: self.plugin_verpasst.load(Ordering::Relaxed),
            verteilung: self.verteilung.iter().map(|v| v.load(Ordering::Relaxed)).collect(),
            takt_max_ms: self.takt_max_ns.load(Ordering::Relaxed) as f32 / 1e6,
            takt_spaet: self.takt_spaet.load(Ordering::Relaxed),
        }
    }
}

/// Zustand der Messung im Audio-Thread.
#[derive(Debug, Default)]
pub(crate) struct Lastmesser {
    fenster_ns: u64,
    fenster_dauer_ns: u64,
    fenster_spitze: f32,
    /// gehaltene Spitze und wie lange sie noch steht (ns Audiozeit)
    halten: f32,
    halten_rest_ns: u64,
    /// Beginn und Größe des vorigen Blocks (für den Takt)
    letzter_start: u64,
    letzter_n: usize,
}

impl Lastmesser {
    /// Ein Block von `n` Frames bei `sr` Hz begann bei `t0` (ns, monotone Uhr) und brauchte
    /// `ns` Rechenzeit. Echtzeitfest.
    pub fn block(&mut self, a: &LastAnzeige, sr: f64, n: usize, t0: u64, ns: u64) {
        if n == 0 || sr <= 0.0 {
            return;
        }
        let dauer = (n as f64 / sr * 1e9) as u64;
        if dauer == 0 {
            return;
        }
        let prozent = (ns as f64 / dauer as f64 * 100.0) as f32;
        // Diagnose
        a.bloecke.fetch_add(1, Ordering::Relaxed);
        a.summe_ns.fetch_add(ns, Ordering::Relaxed);
        a.dauer_ns.fetch_add(dauer, Ordering::Relaxed);
        if ns > a.max_ns.load(Ordering::Relaxed) {
            a.max_ns.store(ns, Ordering::Relaxed);
        }
        if prozent > a.max_prozent.lesen() {
            a.max_prozent.setzen(prozent);
        }
        if ns > dauer {
            a.ueberlast.fetch_add(1, Ordering::Relaxed);
        }
        a.verteilung[stufe(prozent)].fetch_add(1, Ordering::Relaxed);
        // Takt: nur zwischen zwei gleich großen Blöcken (ein neuer Puffer verschiebt ihn)
        if self.letzter_start != 0 && self.letzter_n == n && t0 > self.letzter_start {
            let abstand = t0 - self.letzter_start;
            if abstand > dauer {
                let spaet = abstand - dauer;
                if spaet > a.takt_max_ns.load(Ordering::Relaxed) {
                    a.takt_max_ns.store(spaet, Ordering::Relaxed);
                }
                if spaet as f64 > dauer as f64 * TAKT_SPAET_ANTEIL {
                    a.takt_spaet.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        self.letzter_start = t0;
        self.letzter_n = n;
        // Kopfzeile: Spitze sofort, wenn sie höher ist; sonst bleibt sie HALTEN_S stehen
        self.fenster_ns += ns;
        self.fenster_dauer_ns += dauer;
        self.fenster_spitze = self.fenster_spitze.max(prozent);
        if prozent >= self.halten {
            self.halten = prozent;
            self.halten_rest_ns = (HALTEN_S * 1e9) as u64;
            a.spitze.setzen(prozent);
        } else {
            self.halten_rest_ns = self.halten_rest_ns.saturating_sub(dauer);
        }
        if self.fenster_dauer_ns as f64 >= FENSTER_S * 1e9 {
            a.mittel.setzen((self.fenster_ns as f64 / self.fenster_dauer_ns as f64 * 100.0) as f32);
            if self.halten_rest_ns == 0 {
                // Haltezeit um: auf die Spitze des letzten Fensters fallen
                self.halten = self.fenster_spitze;
                self.halten_rest_ns = (HALTEN_S * 1e9) as u64;
                a.spitze.setzen(self.halten);
            }
            self.fenster_ns = 0;
            self.fenster_dauer_ns = 0;
            self.fenster_spitze = 0.0;
        }
    }
}

/// Stufe der Verteilung für eine Auslastung in Prozent.
fn stufe(prozent: f32) -> usize {
    LAST_STUFEN.iter().position(|g| prozent <= *g).unwrap_or(LAST_STUFEN.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f64 = 48000.0;
    const N: usize = 256;
    /// Blockdauer bei 256 Frames und 48 kHz, ns
    const DAUER: u64 = 5_333_333;

    /// `bloecke` Blöcke im Takt mit der Auslastung `prozent(i)`; gibt alle Werte zurück, die die
    /// Kopfzeile dabei zu sehen bekäme (Mittel, Spitze) – je Block einer.
    fn lauf(m: &mut Lastmesser, a: &LastAnzeige, t: &mut u64, bloecke: usize, prozent: impl Fn(usize) -> f64) -> Vec<(f32, f32)> {
        (0..bloecke)
            .map(|i| {
                m.block(a, SR, N, *t, (DAUER as f64 * prozent(i) / 100.0) as u64);
                *t += DAUER;
                (a.mittel.lesen(), a.spitze.lesen())
            })
            .collect()
    }

    /// OSY-90: Die Zahl der Kopfzeile wechselt nur wenige Male je Sekunde, auch wenn die
    /// Auslastung von Block zu Block springt. Vorher (höchster Block seit dem letzten Bild)
    /// wechselte sie bei jedem Bild.
    #[test]
    fn mittel_wechselt_nur_wenige_male_je_sekunde() {
        let (mut m, a, mut t) = (Lastmesser::default(), LastAnzeige::default(), 1_000_000u64);
        // 3 s, Auslastung springt je Block zwischen 4 und 20 % und steigt dabei langsam an
        // (so hat jedes Fenster einen anderen Mittelwert)
        let bloecke = (3.0 * SR / N as f64) as usize;
        let werte = lauf(&mut m, &a, &mut t, bloecke, |i| if i % 2 == 0 { 4.0 } else { 20.0 } + i as f64 * 0.005);
        let wechsel = werte.windows(2).filter(|w| w[0].0 != w[1].0).count();
        assert!((8..=11).contains(&wechsel), "Mittel wechselte {wechsel}-mal in 3 s, erwartet etwa 10 (alle {FENSTER_S} s)");
        let mittel = werte.last().unwrap().0;
        assert!((12.0..16.0).contains(&mittel), "Mittel {mittel}, erwartet 12 bis 16 %");
    }

    /// Die Spitze springt sofort hoch, bleibt etwa [`HALTEN_S`] stehen und fällt dann zurück.
    #[test]
    fn spitze_bleibt_kurz_stehen() {
        let (mut m, a, mut t) = (Lastmesser::default(), LastAnzeige::default(), 1_000_000u64);
        let je_s = SR / N as f64;
        lauf(&mut m, &a, &mut t, je_s as usize, |_| 5.0);
        assert!((a.spitze.lesen() - 5.0).abs() < 0.01);
        // ein einzelner Block mit 70 %
        lauf(&mut m, &a, &mut t, 1, |_| 70.0);
        assert!((a.spitze.lesen() - 70.0).abs() < 0.01, "Spitze steht sofort");
        // danach ruhig: 1,5 s später steht sie noch, 2,5 s später ist sie zurück
        let werte = lauf(&mut m, &a, &mut t, (2.6 * je_s) as usize, |_| 5.0);
        let nach = |s: f64| werte[(s * je_s) as usize].1;
        assert!((nach(1.5) - 70.0).abs() < 0.01, "nach 1,5 s: {}", nach(1.5));
        assert!((nach(2.5) - 5.0).abs() < 0.01, "nach 2,5 s: {}", nach(2.5));
        // und sie wechselt dabei selten: hoch, zurück
        let wechsel = werte.windows(2).filter(|w| w[0].1 != w[1].1).count();
        assert_eq!(wechsel, 1, "Spitze wechselte {wechsel}-mal");
    }

    /// Diagnose: Überlast, Verteilung, Höchstwert und verspätete Aufrufe werden gezählt.
    #[test]
    fn diagnose_zaehlt() {
        let (mut m, a, mut t) = (Lastmesser::default(), LastAnzeige::default(), 1_000_000u64);
        lauf(&mut m, &a, &mut t, 100, |i| if i == 50 { 130.0 } else { 9.0 });
        // ein Aufruf kommt eine ganze Blockdauer zu spät
        t += DAUER;
        lauf(&mut m, &a, &mut t, 10, |_| 0.5);
        let b = a.bericht();
        assert_eq!(b.bloecke, 110);
        assert_eq!(b.ueberlast, 1);
        assert!((b.max_prozent - 130.0).abs() < 0.1);
        assert_eq!(b.verteilung[stufe(9.0)], 99);
        assert_eq!(b.verteilung[0], 10);
        assert_eq!(*b.verteilung.last().unwrap(), 1);
        assert_eq!(b.takt_spaet, 1);
        assert!((b.takt_max_ms - DAUER as f32 / 1e6).abs() < 0.01, "{}", b.takt_max_ms);
        a.zuruecksetzen();
        assert_eq!(a.bericht().bloecke, 0);
        assert_eq!(a.bericht().ueberlast, 0);
    }
}
