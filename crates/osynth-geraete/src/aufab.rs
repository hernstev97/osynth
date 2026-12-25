//! Dreiband-Kompressor auf- und abwärts (OSY-110): drei feste Bänder, jedes hebt Leises an und
//! senkt Lautes ab. Ein Regler „Tiefe“ bestimmt, wie viel davon wirkt.
//!
//! Vorbild für Umfang und Klang ist der bekannte Dreiband-Kompressor „OTT“ (Xfer), der selbst
//! eine Voreinstellung eines Multiband-Kompressors nachbildet. Schwellen, Verhältnisse, Zeiten
//! und Bandpegel unten folgen den öffentlich beschriebenen Werten dieser Voreinstellung (A);
//! gemessen am Original ist nichts (keine Freigabe, Auftrag 0293).
//!
//! ## Signalfluss
//!
//! ```text
//! Eingang ─ × Eingang ─ Frequenzweiche ─┬─ Tiefen ─ × g₀ ─┐
//!                                       ├─ Mitten ─ × g₁ ─┼─ Summe ─ × Ausgang ─ Ausgang
//!                                       └─ Höhen  ─ × g₂ ─┘
//!   je Band:  Hüllkurve → Attack/Release → Kennlinie auf + ab → g
//! ```
//!
//! * **Frequenzweiche** (B, M): die Weiche des Modus „Minimal“ der Multiband-Dynamik
//!   ([`Weiche`]), zwei Kanten mit 24 dB/Okt bei [`AUFAB_TRENNUNG_HZ`]. Die Summe der Bänder
//!   ist ein Allpass: Bei Tiefe 0 und Bandpegel 0 bleibt der Betrag des Frequenzgangs flach
//!   (Test `tiefe_null_ist_im_betrag_neutral`), die Phase dreht an den Kanten.
//! * **Hüllkurve** (B): Betrag des analytischen Signals je Kanal ([`Huellkurve`]), beide Kanäle
//!   über das Maximum verknüpft, danach ein Folger mit Attack und Release des Bands. Ein
//!   eingeschwungener Ton hat eine konstante Hüllkurve: Die Regelung moduliert ihn auch bei
//!   kurzen Zeiten nicht mit seiner doppelten Frequenz. Ein Sinus mit der Spitze 0 dBFS liest
//!   0 dB.
//! * **Kennlinie** je Band, in dB ([`Band::kennlinie_db`]):
//!   * abwärts: über der Schwelle `S_ab` wird um `(L − S_ab) · (1 − 1/R_ab)` abgesenkt,
//!   * aufwärts: unter der Schwelle `S_auf` wird um `(S_auf − L) · (1 − 1/R_auf)` angehoben,
//!     höchstens um [`AUF_MAX_DB`],
//!   * dazu der feste Bandpegel der Voreinstellung.
//!
//!   `Pegeländerung = Tiefe · (Auf · aufwärts + Ab · abwärts + Bandpegel der Voreinstellung)
//!   + Pegel des Bands`. Bei Tiefe 0 bleibt nur der Regler „Pegel“.
//! * **Zeit** streckt oder staucht Attack und Release aller Bänder.
//!
//! ## Latenz
//! Keine: Die Weiche ist minimalphasig, die Regelung ohne Vorausschau.
use crate::bausteine::denormal::Schutz;
use crate::bausteine::glaettung::{Rampe, db_zu_faktor, db_zu_faktor_schnell};
use crate::bausteine::huellkurve::koeff;
use crate::multiband::filter::{HuellkurveStereo, Kante};
use crate::multiband::weiche::{KantenPlan, Weiche};
use crate::{Anzeige, AtomF32, Geraet};
use osynth_modell::{AUFAB_BAENDER, AUFAB_TRENNUNG_HZ, aufab_param};

/// Flanke der beiden Kanten in dB je Oktave (A)
pub const FLANKE_DB_OKT: f64 = 24.0;
/// Größte Anhebung der Kompression nach oben in dB bei voller Tiefe (A): Darunter (ab etwa
/// −88 dBFS) wächst sie nicht weiter, damit Rauschen und Stille nicht beliebig hochgezogen werden.
pub const AUF_MAX_DB: f64 = 36.0;
/// Untergrenze des Pegels am Detektor in dBFS
const PEGEL_BODEN_DB: f64 = -140.0;
/// Dauer, in der die Regler gleiten
const RAMPE_S: f64 = 0.010;
/// Punkte der Anzeige je Sekunde
const ANZEIGE_JE_S: f64 = 60.0;

/// Feste Werte eines Bands (A: öffentlich beschriebene Werte der bekannten Voreinstellung).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    /// Schwelle der Kompression nach oben in dBFS
    pub schwelle_auf_db: f64,
    /// Verhältnis nach oben (4,17 heißt: 4,17 dB unter der Schwelle werden zu 1 dB)
    pub ratio_auf: f64,
    /// Schwelle der Kompression nach unten in dBFS
    pub schwelle_ab_db: f64,
    /// Verhältnis nach unten (`f64::INFINITY` = Begrenzer)
    pub ratio_ab: f64,
    pub attack_s: f64,
    pub release_s: f64,
    /// Bandpegel der Voreinstellung in dB
    pub pegel_db: f64,
}

/// Die drei Bänder: Tiefen, Mitten, Höhen.
pub const BAENDER: [Band; AUFAB_BAENDER] = [
    Band { schwelle_auf_db: -40.8, ratio_auf: 4.17, schwelle_ab_db: -33.8, ratio_ab: 66.7, attack_s: 0.0478, release_s: 0.282, pegel_db: 10.3 },
    Band { schwelle_auf_db: -41.8, ratio_auf: 4.17, schwelle_ab_db: -30.2, ratio_ab: 66.7, attack_s: 0.0224, release_s: 0.282, pegel_db: 5.7 },
    Band { schwelle_auf_db: -40.8, ratio_auf: 4.17, schwelle_ab_db: -35.5, ratio_ab: f64::INFINITY, attack_s: 0.0135, release_s: 0.132, pegel_db: 10.3 },
];

impl Band {
    /// Anhebung durch die Kompression nach oben beim Pegel `l` (dBFS), dB ≥ 0.
    #[inline]
    pub fn aufwaerts_db(&self, l: f64) -> f64 {
        ((self.schwelle_auf_db - l) * (1.0 - 1.0 / self.ratio_auf)).clamp(0.0, AUF_MAX_DB)
    }

    /// Absenkung durch die Kompression nach unten beim Pegel `l` (dBFS), dB ≤ 0.
    #[inline]
    pub fn abwaerts_db(&self, l: f64) -> f64 {
        -((l - self.schwelle_ab_db) * (1.0 - 1.0 / self.ratio_ab)).max(0.0)
    }

    /// Pegeländerung des Bands in dB beim Pegel `l` (dBFS) am Detektor, ohne den Regler „Pegel“.
    #[inline]
    pub fn kennlinie_db(&self, l: f64, tiefe: f64, auf: f64, ab: f64) -> f64 {
        tiefe * (auf * self.aufwaerts_db(l) + ab * self.abwaerts_db(l) + self.pegel_db)
    }
}

/// Was ein Band der Oberfläche zeigt.
pub struct AufAbBandAnzeige {
    /// Pegel am Detektor im Augenblick, dBFS
    pub pegel_db: AtomF32,
    /// Pegeländerung durch die Kompression im Augenblick, dB mit Vorzeichen (ohne Bandpegel der
    /// Voreinstellung und ohne den Regler „Pegel“: nur auf und ab)
    pub gain_db: AtomF32,
    /// stärkste Anhebung seit dem letzten Lesen, dB ≥ 0 (mit `tauschen(0.0)` holen)
    pub gain_max_db: AtomF32,
    /// stärkste Absenkung seit dem letzten Lesen, dB ≤ 0 (mit `tauschen(0.0)` holen)
    pub gain_min_db: AtomF32,
}

/// Anzeige des Dreiband-Kompressors: je Band Pegel und Pegeländerung.
pub struct AufAbAnzeige {
    pub band: [AufAbBandAnzeige; AUFAB_BAENDER],
}

impl AufAbAnzeige {
    pub(crate) fn neu() -> AufAbAnzeige {
        AufAbAnzeige {
            band: std::array::from_fn(|_| AufAbBandAnzeige { pegel_db: AtomF32::neu(-200.0), gain_db: AtomF32::neu(0.0), gain_max_db: AtomF32::neu(0.0), gain_min_db: AtomF32::neu(0.0) }),
        }
    }
}

/// Laufender Zustand eines Bands.
struct Lauf {
    hk: HuellkurveStereo,
    /// Folger auf der linearen Hüllkurve
    folger: f64,
    auf: Rampe,
    ab: Rampe,
    /// Regler „Pegel“ in dB
    pegel: Rampe,
    /// für die Anzeige: Pegel am Detektor und Regelung (auf + ab) des letzten Samples
    pegel_db: f64,
    regelung_db: f64,
}

pub struct AufAb {
    sr: f64,
    weiche: Weiche,
    baender: [Lauf; AUFAB_BAENDER],
    tiefe: Rampe,
    eingang: Rampe,
    ausgang: Rampe,
    zeit: f64,
    /// Glättung der Folger je Band: (Attack, Release), als Anteil je Sample
    alpha: [(f64, f64); AUFAB_BAENDER],
    spalte: usize,
    spalte_i: usize,
    /// Stille-Schnellpfad (blockgrößen-invariant)
    hat_signal: bool,
    stille_proben: u32,
}

impl AufAb {
    pub fn neu(abtastrate: f64, _max_block: usize) -> AufAb {
        let sr = abtastrate.max(1000.0);
        let mut weiche = Weiche::neu();
        let kante = Kante::aus_flanke(FLANKE_DB_OKT);
        // über der halben Abtastrate gibt es keine Kante (sehr niedrige Abtastraten)
        let plan: Vec<KantenPlan> = AUFAB_TRENNUNG_HZ.iter().map(|hz| KantenPlan { kante, hz: hz.min(0.45 * sr) }).collect();
        weiche.setzen(&plan, sr, 0);
        let mut a = AufAb {
            sr,
            weiche,
            baender: std::array::from_fn(|_| Lauf {
                hk: HuellkurveStereo::default(),
                folger: 0.0,
                auf: Rampe::neu(1.0, RAMPE_S, sr),
                ab: Rampe::neu(1.0, RAMPE_S, sr),
                pegel: Rampe::neu(0.0, RAMPE_S, sr),
                pegel_db: PEGEL_BODEN_DB,
                regelung_db: 0.0,
            }),
            tiefe: Rampe::neu(0.5, RAMPE_S, sr),
            eingang: Rampe::neu(1.0, RAMPE_S, sr),
            ausgang: Rampe::neu(1.0, RAMPE_S, sr),
            zeit: 1.0,
            alpha: [(0.0, 0.0); AUFAB_BAENDER],
            spalte: (sr / ANZEIGE_JE_S).round().max(1.0) as usize,
            spalte_i: 0,
            hat_signal: false,
            stille_proben: 0,
        };
        a.zeiten();
        a
    }

    #[inline]
    fn rampe_ruht(&self) -> bool {
        !self.tiefe.laeuft()
            && !self.eingang.laeuft()
            && !self.ausgang.laeuft()
            && self.baender.iter().all(|b| !b.auf.laeuft() && !b.ab.laeuft() && !b.pegel.laeuft())
    }

    #[inline]
    fn stille_vorruecken(&mut self, anzahl: usize, az: &AufAbAnzeige) {
        if anzahl == 0 {
            return;
        }
        let gesamt = self.spalte_i + anzahl;
        if gesamt >= self.spalte {
            self.spalte_i = gesamt % self.spalte;
            let tiefe = self.tiefe.wert();
            for (idx, (lauf, a)) in self.baender.iter_mut().zip(&az.band).enumerate() {
                let fest = &BAENDER[idx];
                let regelung = lauf.auf.wert() * fest.aufwaerts_db(PEGEL_BODEN_DB)
                    + lauf.ab.wert() * fest.abwaerts_db(PEGEL_BODEN_DB);
                lauf.pegel_db = PEGEL_BODEN_DB;
                lauf.regelung_db = tiefe * regelung;
                let g = lauf.regelung_db as f32;
                a.pegel_db.setzen(PEGEL_BODEN_DB as f32);
                a.gain_db.setzen(g);
                if g > 0.0 {
                    a.gain_max_db.anheben(g);
                } else if g < a.gain_min_db.lesen() {
                    a.gain_min_db.setzen(g);
                }
            }
        } else {
            self.spalte_i = gesamt;
        }
    }

    fn zeiten(&mut self) {
        for (a, b) in self.alpha.iter_mut().zip(&BAENDER) {
            *a = (1.0 - koeff(b.attack_s * self.zeit, self.sr), 1.0 - koeff(b.release_s * self.zeit, self.sr));
        }
    }
}

impl Geraet for AufAb {
    fn parameter(&mut self, id: u32, wert: f64) {
        use aufab_param::*;
        if !wert.is_finite() {
            return;
        }
        match id {
            TIEFE => self.tiefe.ziel(wert.clamp(0.0, 1.0)),
            ZEIT => {
                let z = if wert.is_finite() { wert.clamp(0.1, 10.0) } else { 1.0 };
                if z != self.zeit {
                    self.zeit = z;
                    self.zeiten();
                }
            }
            EINGANG => self.eingang.ziel(db_zu_faktor(wert.clamp(-24.0, 24.0))),
            AUSGANG => self.ausgang.ziel(db_zu_faktor(wert.clamp(-24.0, 24.0))),
            _ => {
                if let Some((b, k)) = zerlegen(id) {
                    let band = &mut self.baender[b];
                    match k {
                        AUF => band.auf.ziel(wert.clamp(0.0, 1.0)),
                        AB => band.ab.ziel(wert.clamp(0.0, 1.0)),
                        PEGEL => band.pegel.ziel(wert.clamp(-24.0, 24.0)),
                        _ => {}
                    }
                }
            }
        }
    }

    fn einrasten(&mut self) {
        self.tiefe.einrasten();
        self.eingang.einrasten();
        self.ausgang.einrasten();
        for b in self.baender.iter_mut() {
            b.auf.einrasten();
            b.ab.einrasten();
            b.pegel.einrasten();
        }
    }

    fn prozess(&mut self, l: &mut [f32], r: &mut [f32], _sidechain: Option<[&[f32]; 2]>, anzeige: &Anzeige) {
        let _schutz = Schutz::an();
        let az = &anzeige.aufab;
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let mut start = 0usize;
        if !self.hat_signal && self.rampe_ruht() {
            while start < n && l[start] == 0.0 && r[start] == 0.0 {
                start += 1;
            }
            if start > 0 {
                self.stille_vorruecken(start, az);
            }
            if start == n {
                return;
            }
            self.hat_signal = true;
            self.stille_proben = 0;
        }
        let stille_schwelle = (0.050 * self.sr).ceil() as u32;
        let mut i = start;
        while i < n {
            // Selbstheilung gegen einseitiges wie beidseitiges NaN/Inf
            let (roh_l, roh_r) = (l[i], r[i]);
            let g_ein = self.eingang.weiter();
            let x = [if roh_l.is_finite() { roh_l as f64 * g_ein } else { 0.0 }, if roh_r.is_finite() { roh_r as f64 * g_ein } else { 0.0 }];
            let tiefe = self.tiefe.weiter();
            let AufAb { weiche, baender, alpha, .. } = self;
            let y = weiche.schritt(x, |b, s| {
                let lauf = &mut baender[b];
                let fest = &BAENDER[b];
                let e2 = lauf.hk.schritt_quadrat(s);
                let e = e2[0].max(e2[1]).sqrt();
                let (a_att, a_rel) = alpha[b];
                lauf.folger += if e > lauf.folger { a_att } else { a_rel } * (e - lauf.folger);
                let pegel = (20.0 * lauf.folger.max(1.0e-7).log10()).max(PEGEL_BODEN_DB);
                let (auf, ab) = (lauf.auf.weiter(), lauf.ab.weiter());
                let regelung = auf * fest.aufwaerts_db(pegel) + ab * fest.abwaerts_db(pegel);
                lauf.pegel_db = pegel;
                lauf.regelung_db = tiefe * regelung;
                let g = db_zu_faktor_schnell(tiefe * (regelung + fest.pegel_db) + lauf.pegel.weiter());
                [s[0] * g, s[1] * g]
            });
            let g_aus = self.ausgang.weiter();
            let mut aus = [y[0] * g_aus, y[1] * g_aus];
            if !aus[0].is_finite() || !aus[1].is_finite() {
                self.zuruecksetzen();
                aus = [0.0, 0.0];
            }
            let out_l = aus[0] as f32;
            let out_r = aus[1] as f32;
            l[i] = out_l;
            r[i] = out_r;
            // Anzeige: unabhängig von der Blockgröße
            self.spalte_i += 1;
            if self.spalte_i >= self.spalte {
                self.spalte_i = 0;
                for (lauf, a) in self.baender.iter().zip(&az.band) {
                    let g = lauf.regelung_db as f32;
                    a.pegel_db.setzen(lauf.pegel_db as f32);
                    a.gain_db.setzen(g);
                    if g > 0.0 {
                        a.gain_max_db.anheben(g);
                    } else if g < a.gain_min_db.lesen() {
                        a.gain_min_db.setzen(g);
                    }
                }
            }
            if roh_l == 0.0 && roh_r == 0.0 && out_l == 0.0 && out_r == 0.0 {
                self.stille_proben = self.stille_proben.saturating_add(1);
                if self.stille_proben >= stille_schwelle
                    && self.rampe_ruht()
                    && self.weiche.still()
                    && self.baender.iter().all(|b| b.folger < 1e-18 && b.hk.still())
                {
                    self.weiche.zuruecksetzen();
                    for b in self.baender.iter_mut() {
                        b.hk.zuruecksetzen();
                        b.folger = 0.0;
                    }
                    self.hat_signal = false;
                    self.stille_proben = 0;
                    let mut j = i + 1;
                    while j < n && l[j] == 0.0 && r[j] == 0.0 {
                        j += 1;
                    }
                    let uebersprungen = j - (i + 1);
                    if uebersprungen > 0 {
                        self.stille_vorruecken(uebersprungen, az);
                    }
                    if j == n {
                        return;
                    }
                    self.hat_signal = true;
                    i = j;
                    continue;
                }
            } else {
                self.stille_proben = 0;
            }
            i += 1;
        }
        if self.weiche.kaputt() || self.baender.iter().any(|b| !b.folger.is_finite()) {
            self.zuruecksetzen();
        }
    }

    fn zuruecksetzen(&mut self) {
        self.weiche.zuruecksetzen();
        for b in self.baender.iter_mut() {
            b.hk.zuruecksetzen();
            b.folger = 0.0;
            b.pegel_db = PEGEL_BODEN_DB;
            b.regelung_db = 0.0;
        }
        self.spalte_i = 0;
        self.hat_signal = false;
        self.stille_proben = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kennlinie_je_band() {
        for b in &BAENDER {
            // zwischen den Schwellen: keine Regelung
            let mitte = 0.5 * (b.schwelle_auf_db + b.schwelle_ab_db);
            assert_eq!(b.aufwaerts_db(mitte), 0.0);
            assert_eq!(b.abwaerts_db(mitte), 0.0);
            // 10 dB unter der unteren Schwelle: Anhebung um 10 · (1 − 1/4,17) = 7,6 dB
            assert!((b.aufwaerts_db(b.schwelle_auf_db - 10.0) - 7.602).abs() < 1e-3);
            // 10 dB über der oberen Schwelle
            let soll = -10.0 * (1.0 - 1.0 / b.ratio_ab);
            assert!((b.abwaerts_db(b.schwelle_ab_db + 10.0) - soll).abs() < 1e-12);
            // die Anhebung ist begrenzt, auch bei Stille
            assert_eq!(b.aufwaerts_db(-200.0), AUF_MAX_DB);
            // Tiefe 0: nichts; halbe Tiefe: die Hälfte in dB
            assert_eq!(b.kennlinie_db(-60.0, 0.0, 1.0, 1.0), 0.0);
            assert!((b.kennlinie_db(-60.0, 0.5, 1.0, 1.0) - 0.5 * b.kennlinie_db(-60.0, 1.0, 1.0, 1.0)).abs() < 1e-12);
            // nur ab bzw. nur auf
            assert_eq!(b.kennlinie_db(-60.0, 1.0, 0.0, 1.0), b.pegel_db);
            assert_eq!(b.kennlinie_db(0.0, 1.0, 1.0, 0.0), b.pegel_db);
        }
        // Höhen: Begrenzer
        assert_eq!(BAENDER[2].abwaerts_db(-25.5), -10.0);
    }
}
