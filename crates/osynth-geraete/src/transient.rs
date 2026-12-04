//! Transient-Shaper (OSY-109): Anschlag und Ausklang getrennt lauter oder leiser, unabhängig
//! vom Pegel. Es gibt keine Schwelle und keine Sidechain: Leise und laute Schläge werden gleich
//! behandelt.
//!
//! Das Prinzip ist das der bekannten Hardware (zwei Paare von Hüllkurvenfolgern, deren
//! Unterschied die Pegeländerung steuert); Zeiten und Maße sind ein eigener Entwurf (A) und am
//! Messplatz nachgemessen (`docs/messungen/messplatz/osy-106/`).
//!
//! ## Signalfluss
//!
//! ```text
//! Eingang ─┬─ Verzögerung (Vorausschau 1,5 ms) ───────────────── × g ─┬─ Mix ─ × Ausgang ─ Ausgang
//!          │                                                      ▲    │
//!          └─ Hüllkurve ─┬─ schnell / langsam  → Anschlag ─┐      │    └ (trocken, gleich verzögert)
//!                        └─ kurz / lang        → Ausklang ─┴ glätten
//! ```
//!
//! * **Hüllkurve** (B): Betrag des analytischen Signals je Kanal ([`Huellkurve`], das
//!   Hilbert-Paar der Multiband-Dynamik), beide Kanäle über das Maximum verknüpft. Ein
//!   eingeschwungener Ton hat damit eine **konstante** Hüllkurve; die Regelung moduliert ihn
//!   nicht mit seiner doppelten Frequenz und klirrt nicht. Weil tiefe Töne im Hilbert-Paar
//!   länger laufen, zählt zusätzlich der Betrag des Samples: Kein Anschlag kommt zu spät.
//! * **Anschlag** (A): zwei Folger mit gleichem Release ([`REL_ANSCHLAG_S`]), einer mit
//!   schnellem ([`ATT_SCHNELL_S`]), einer mit langsamem Attack ([`ATT_LANGSAM_S`]). Ihr
//!   Abstand in dB ist nur während eines Anschlags größer als null.
//! * **Ausklang** (A): zwei Folger mit gleichem schnellem Attack, einer mit kurzem
//!   ([`REL_KURZ_S`]), einer mit langem Release ([`REL_LANG_S`]). Ihr Abstand in dB wächst,
//!   solange ein Klang schneller abfällt als der lange Folger.
//! * **Pegeländerung:** `Anschlag · 15 dB · tanh(Abstand / 15 dB) + Ausklang · 24 dB ·
//!   tanh(Abstand / 24 dB)`. Für kleine Abstände ist das der Abstand selbst: Bei +100 % folgt
//!   der Ausklang dem langen Folger (er klingt so lange wie dieser), bei −100 % fällt er doppelt
//!   so schnell; beim Anschlag entsprechend. Bei 0 % ist die Pegeländerung exakt 0 dB.
//!   Abstände unter [`TOTZONE_DB`] zählen nicht: Ein stehender Ton bleibt bitgenau unberührt.
//! * **Vorausschau:** Die Pegeländerung wird über [`VORAUSSCHAU_S`] gemittelt und trifft das um
//!   dieselbe Zeit verzögerte Signal. So ist sie schon da, wenn der Anschlag kommt, und sie
//!   ändert sich nie sprunghaft.
//!
//! ## Latenz
//! Fest [`latenz_samples`] (1,5 ms; bei 48 kHz 72 Samples), unabhängig von jeder Einstellung.
//! Der trockene Anteil von „Mix“ läuft durch dieselbe Verzögerung.
use crate::bausteine::denormal::Schutz;
use crate::bausteine::glaettung::{Rampe, db_zu_faktor};
use crate::bausteine::huellkurve::koeff;
use crate::multiband::filter::Huellkurve;
use crate::{Anzeige, AtomF32, Geraet, LimiterVerlauf};
use osynth_modell::{TRANSIENT_ATTACK_MAX_DB, TRANSIENT_SUSTAIN_MAX_DB, transient_param};

/// Vorausschau und zugleich Mittelungszeit der Pegeländerung in Sekunden
pub const VORAUSSCHAU_S: f64 = 0.0015;
/// Attack des schnellen Folgers und beider Folger des Ausklangs (A)
pub const ATT_SCHNELL_S: f64 = 0.0003;
/// Attack des langsamen Folgers: so lange dauert ein „Anschlag“ (A)
pub const ATT_LANGSAM_S: f64 = 0.015;
/// Release beider Folger des Anschlags (A)
pub const REL_ANSCHLAG_S: f64 = 0.020;
/// Release des kurzen Folgers des Ausklangs (A)
pub const REL_KURZ_S: f64 = 0.040;
/// Release des langen Folgers des Ausklangs: so lang klingt es bei +100 % höchstens aus (A)
pub const REL_LANG_S: f64 = 0.600;
/// Unter diesem Pegel (linear, −90 dBFS) wird nichts mehr geformt: Der Boden zählt zu beiden
/// Folgern eines Paars, ihr Abstand geht dort gegen null.
pub const BODEN: f64 = 3.162e-5;
/// Abstände unter diesem Wert zählen nicht (dB). Die Hüllkurve eines stehenden Tons ist nur
/// fast konstant (das Hilbert-Paar ist bei 50 Hz auf 0,04 dB genau, darunter weniger); ohne
/// diese Schwelle regelte das Gerät dieser Welligkeit nach (gemessen bei 50 Hz: +0,14 dB Pegel,
/// −76 dB Klirr). Mit ihr bleibt ein stehender Ton ab 30 Hz bitgenau unberührt (M, Test
/// `eingeschwungener_ton_bleibt_unberuehrt_und_klirrt_nicht`).
pub const TOTZONE_DB: f64 = 0.3;
/// Dauer, in der die Regler gleiten
const RAMPE_S: f64 = 0.010;
/// Punkte des Verlaufs je Sekunde
const VERLAUF_JE_S: f64 = 60.0;

/// Was der Transient-Shaper der Oberfläche zeigt.
pub struct TransientAnzeige {
    /// je Punkt: Spitze am Eingang (linear), Spitze am Ausgang (linear), Pegeländerung in dB
    /// mit Vorzeichen (der Wert der Spalte mit dem größten Betrag)
    pub verlauf: LimiterVerlauf,
    /// stärkste Anhebung seit dem letzten Lesen, dB ≥ 0 (mit `tauschen(0.0)` holen)
    pub gain_max_db: AtomF32,
    /// stärkste Absenkung seit dem letzten Lesen, dB ≤ 0 (mit `tauschen(0.0)` holen)
    pub gain_min_db: AtomF32,
}

impl TransientAnzeige {
    pub(crate) fn neu() -> TransientAnzeige {
        TransientAnzeige { verlauf: LimiterVerlauf::neu(), gain_max_db: AtomF32::neu(0.0), gain_min_db: AtomF32::neu(0.0) }
    }
}

/// Gemeldete Latenz in Samples bei dieser Abtastrate. Hängt von keiner Einstellung ab.
pub fn latenz_samples(abtastrate: f64) -> usize {
    (VORAUSSCHAU_S * abtastrate.max(1000.0)).round().max(1.0) as usize
}

/// Folger mit getrenntem Attack und Release auf der linearen Hüllkurve.
#[inline]
fn folgen(zustand: &mut f64, x: f64, a_att: f64, a_rel: f64) -> f64 {
    let a = if x > *zustand { a_att } else { a_rel };
    *zustand += a * (x - *zustand);
    *zustand
}

/// Pegeländerung in dB aus den Abständen der beiden Folgerpaare (dB, ≥ 0) und den Reglern
/// (−1 … +1). Dieselbe Rechnung für Rechenkern und Tests.
#[inline]
pub fn pegelaenderung_db(abstand_anschlag: f64, abstand_ausklang: f64, attack: f64, sustain: f64) -> f64 {
    attack * TRANSIENT_ATTACK_MAX_DB * (abstand_anschlag / TRANSIENT_ATTACK_MAX_DB).tanh() + sustain * TRANSIENT_SUSTAIN_MAX_DB * (abstand_ausklang / TRANSIENT_SUSTAIN_MAX_DB).tanh()
}

pub struct TransientShaper {
    la: usize,
    attack: Rampe,
    sustain: Rampe,
    ausgang: Rampe,
    mix: Rampe,
    hk: [Huellkurve; 2],
    schnell: f64,
    langsam: f64,
    kurz: f64,
    lang: f64,
    a_schnell: f64,
    a_langsam: f64,
    a_rel_anschlag: f64,
    a_rel_kurz: f64,
    a_rel_lang: f64,
    /// die letzten `la` Pegeländerungen in dB und ihre Summe (gleitendes Mittel)
    g_ring: Box<[f64]>,
    g_summe: f64,
    /// Signal, um `la` Samples verzögert
    ring: [Box<[f64]>; 2],
    pos: usize,
    // Sammler für einen Punkt des Verlaufs
    spalte: usize,
    spalte_i: usize,
    ein_max: f64,
    aus_max: f64,
    g_spalte: f64,
}

impl TransientShaper {
    pub fn neu(abtastrate: f64, _max_block: usize) -> TransientShaper {
        let sr = abtastrate.max(1000.0);
        let la = latenz_samples(sr);
        TransientShaper {
            la,
            attack: Rampe::neu(0.0, RAMPE_S, sr),
            sustain: Rampe::neu(0.0, RAMPE_S, sr),
            ausgang: Rampe::neu(1.0, RAMPE_S, sr),
            mix: Rampe::neu(1.0, RAMPE_S, sr),
            hk: [Huellkurve::default(); 2],
            schnell: 0.0,
            langsam: 0.0,
            kurz: 0.0,
            lang: 0.0,
            a_schnell: 1.0 - koeff(ATT_SCHNELL_S, sr),
            a_langsam: 1.0 - koeff(ATT_LANGSAM_S, sr),
            a_rel_anschlag: 1.0 - koeff(REL_ANSCHLAG_S, sr),
            a_rel_kurz: 1.0 - koeff(REL_KURZ_S, sr),
            a_rel_lang: 1.0 - koeff(REL_LANG_S, sr),
            g_ring: vec![0.0; la].into_boxed_slice(),
            g_summe: 0.0,
            ring: [vec![0.0; la].into_boxed_slice(), vec![0.0; la].into_boxed_slice()],
            pos: 0,
            spalte: (sr / VERLAUF_JE_S).round().max(1.0) as usize,
            spalte_i: 0,
            ein_max: 0.0,
            aus_max: 0.0,
            g_spalte: 0.0,
        }
    }

    fn folger_leeren(&mut self) {
        self.hk = [Huellkurve::default(); 2];
        self.schnell = 0.0;
        self.langsam = 0.0;
        self.kurz = 0.0;
        self.lang = 0.0;
        self.g_ring.fill(0.0);
        self.g_summe = 0.0;
    }
}

impl Geraet for TransientShaper {
    fn parameter(&mut self, id: u32, wert: f64) {
        use transient_param::*;
        if !wert.is_finite() {
            return;
        }
        match id {
            ATTACK => self.attack.ziel(wert.clamp(-1.0, 1.0)),
            SUSTAIN => self.sustain.ziel(wert.clamp(-1.0, 1.0)),
            AUSGANG => self.ausgang.ziel(db_zu_faktor(wert.clamp(-24.0, 24.0))),
            MIX => self.mix.ziel(wert.clamp(0.0, 1.0)),
            _ => {}
        }
    }

    fn einrasten(&mut self) {
        self.attack.einrasten();
        self.sustain.einrasten();
        self.ausgang.einrasten();
        self.mix.einrasten();
    }

    fn latenz(&self) -> usize {
        self.la
    }

    fn prozess(&mut self, l: &mut [f32], r: &mut [f32], _sidechain: Option<[&[f32]; 2]>, anzeige: &Anzeige) {
        let _schutz = Schutz::an();
        let az = &anzeige.transient;
        let n = l.len().min(r.len());
        for i in 0..n {
            // Selbstheilung gegen einseitiges wie beidseitiges NaN/Inf
            let x = [if l[i].is_finite() { l[i] as f64 } else { 0.0 }, if r[i].is_finite() { r[i] as f64 } else { 0.0 }];
            // Hüllkurve: Betrag des analytischen Signals, mindestens der Betrag des Samples
            let e = self.hk[0].schritt(x[0]).max(x[0].abs()).max(self.hk[1].schritt(x[1]).max(x[1].abs()));
            let schnell = folgen(&mut self.schnell, e, self.a_schnell, self.a_rel_anschlag);
            let langsam = folgen(&mut self.langsam, e, self.a_langsam, self.a_rel_anschlag);
            let kurz = folgen(&mut self.kurz, e, self.a_schnell, self.a_rel_kurz);
            let lang = folgen(&mut self.lang, e, self.a_schnell, self.a_rel_lang);
            let attack = self.attack.weiter();
            let sustain = self.sustain.weiter();
            // Abstände in dB; der Boden macht sie bei Stille zu null. Ohne Regler keine Rechnung:
            // Bei 0 % ist die Pegeländerung exakt 0 dB.
            let g_db = if attack == 0.0 && sustain == 0.0 {
                0.0
            } else {
                let d_anschlag = 20.0 * ((schnell + BODEN) / (langsam + BODEN)).log10();
                let d_ausklang = 20.0 * ((lang + BODEN) / (kurz + BODEN)).log10();
                pegelaenderung_db((d_anschlag - TOTZONE_DB).max(0.0), (d_ausklang - TOTZONE_DB).max(0.0), attack, sustain)
            };
            // gleitendes Mittel über die Vorausschau, Signal um dieselbe Zeit verzögert
            let p = self.pos;
            self.g_summe += g_db - self.g_ring[p];
            self.g_ring[p] = g_db;
            let alt = [self.ring[0][p], self.ring[1][p]];
            self.ring[0][p] = x[0];
            self.ring[1][p] = x[1];
            self.pos = if p + 1 == self.la { 0 } else { p + 1 };
            if self.pos == 0 {
                // die laufende Summe einmal je Umlauf neu bilden: kein Rundungsfehler sammelt sich
                // an, und das Ergebnis hängt nicht an der Blockgröße
                self.g_summe = self.g_ring.iter().sum();
            }
            let mut g_mittel = self.g_summe / self.la as f64;
            if !g_mittel.is_finite() || !self.schnell.is_finite() || !self.lang.is_finite() {
                self.folger_leeren();
                g_mittel = 0.0;
            }
            // Rundungsreste der laufenden Summe dürfen aus „exakt 0 dB“ nichts machen
            let g = if g_mittel.abs() < 1.0e-9 { 1.0 } else { db_zu_faktor(g_mittel) };
            let mix = self.mix.weiter();
            let aus_g = self.ausgang.weiter();
            let f = (1.0 + mix * (g - 1.0)) * aus_g;
            let y = [alt[0] * f, alt[1] * f];
            l[i] = y[0] as f32;
            r[i] = y[1] as f32;
            // Verlauf
            self.ein_max = self.ein_max.max(alt[0].abs()).max(alt[1].abs());
            self.aus_max = self.aus_max.max(y[0].abs()).max(y[1].abs());
            let g_wirksam = g_mittel * mix;
            if g_wirksam.abs() > self.g_spalte.abs() {
                self.g_spalte = g_wirksam;
            }
            self.spalte_i += 1;
            if self.spalte_i >= self.spalte {
                self.spalte_i = 0;
                az.verlauf.schieben(self.ein_max as f32, self.aus_max as f32, self.g_spalte as f32);
                if self.g_spalte > 0.0 {
                    az.gain_max_db.anheben(self.g_spalte as f32);
                } else if (self.g_spalte as f32) < az.gain_min_db.lesen() {
                    az.gain_min_db.setzen(self.g_spalte as f32);
                }
                self.ein_max = 0.0;
                self.aus_max = 0.0;
                self.g_spalte = 0.0;
            }
        }
    }

    fn zuruecksetzen(&mut self) {
        self.folger_leeren();
        self.ring[0].fill(0.0);
        self.ring[1].fill(0.0);
        self.pos = 0;
        self.spalte_i = 0;
        self.ein_max = 0.0;
        self.aus_max = 0.0;
        self.g_spalte = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pegelaenderung_ist_fuer_kleine_abstaende_der_abstand_selbst() {
        assert_eq!(pegelaenderung_db(6.0, 9.0, 0.0, 0.0), 0.0);
        // +100 %: fast der Abstand, −100 %: fast der negative Abstand
        assert!((pegelaenderung_db(1.0, 0.0, 1.0, 0.0) - 1.0).abs() < 0.01);
        assert!((pegelaenderung_db(0.0, 2.0, 0.0, -1.0) + 2.0).abs() < 0.01);
        // große Abstände: begrenzt auf 15 dB (Anschlag) und 24 dB (Ausklang)
        assert!((pegelaenderung_db(200.0, 0.0, 1.0, 0.0) - 15.0).abs() < 1e-4);
        assert!((pegelaenderung_db(0.0, 200.0, 0.0, -1.0) + 24.0).abs() < 1e-4);
        assert!((pegelaenderung_db(200.0, 200.0, -0.5, 0.5) - (-7.5 + 12.0)).abs() < 1e-4);
    }

    #[test]
    fn latenz_ist_anderthalb_millisekunden() {
        assert_eq!(latenz_samples(48_000.0), 72);
        assert_eq!(latenz_samples(44_100.0), 66);
        assert_eq!(latenz_samples(96_000.0), 144);
    }
}
