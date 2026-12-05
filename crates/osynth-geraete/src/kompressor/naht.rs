//! Naht zu den Bausteinen: Parameter-Glättung ([`crate::bausteine::glaettung`]) und
//! Filter ohne Cramping ([`crate::bausteine::filter`]).
//!
//! * [`Gleiter`]: lineare Rampe.
//! * [`PegelGleiter`]: Rampe in dB mit dem linearen Faktor dazu (in Ruhe exakt `1.0` bei 0 dB).
//! * [`SeitenFilter`]: benutzerseitiges Sidechain-Filter (5 Arten).
//! * [`DetektorFilter`]: typ-spezifisches Detektor-Voicing (Sub-HPF bei Bus-VCA, R37-Präsenz
//!   bei Opto, Mitten-Fokus bei FET, Durchlass bei Digital).
//! * [`SignalVoicingFilter`]: subtiles Signalweg-Voicing der sechs Analog-Typen (Option A;
//!   `Klar Digital` ist Durchlass ohne Rechenkosten, 0 Samples Latenz, Stille exakt `0.0`).
use super::schaltung::{DetektorVoicing, SignalTonArt, SignalVoicing};
use crate::bausteine::filter::{Art, Entwerfer, Kaskade, Satz, Vorgabe};
use crate::bausteine::glaettung::{Rampe, db_zu_faktor};
use osynth_modell::ScFilterTyp;
use std::f64::consts::FRAC_1_SQRT_2;

/// Ein Wert, der linear in fester Zeit auf sein Ziel gleitet.
pub type Gleiter = Rampe;

/// Ein Pegel in dB, der gleitet, mit dem linearen Faktor dazu. Der Faktor wird nur während
/// der Fahrt neu gerechnet; in Ruhe ist er exakt der Faktor des Ziels (0 dB = genau 1).
#[derive(Clone, Copy, Debug)]
pub struct PegelGleiter {
    db: Rampe,
    faktor: f64,
}

impl PegelGleiter {
    pub fn neu(dauer_s: f64, abtastrate: f64, start_db: f64) -> PegelGleiter {
        PegelGleiter { db: Rampe::neu(start_db, dauer_s, abtastrate), faktor: faktor(start_db) }
    }

    pub fn ziel(&mut self, db: f64) {
        self.db.ziel(db);
    }

    pub fn einrasten(&mut self) {
        self.db.einrasten();
        self.faktor = faktor(self.db.wert());
    }

    #[inline(always)]
    pub fn weiter(&mut self) -> f64 {
        if self.db.laeuft() {
            self.faktor = faktor(self.db.weiter());
        }
        self.faktor
    }
}

#[inline]
fn faktor(db: f64) -> f64 {
    if db == 0.0 { 1.0 } else { db_zu_faktor(db) }
}

/// Dauer, in der die Filter zu neuen Koeffizienten gleiten
const FILTER_GLEIT_S: f64 = 0.030;

/// Benutzerseitiges Sidechain-Filter des Kompressors.
#[derive(Clone, Debug)]
pub struct SeitenFilter {
    entwerfer: Entwerfer,
    kaskade: Kaskade,
    vorgabe: Option<Vorgabe>,
    schritte: u32,
}

impl SeitenFilter {
    pub fn neu(abtastrate: f64) -> SeitenFilter {
        SeitenFilter {
            entwerfer: Entwerfer::neu(abtastrate),
            kaskade: Kaskade::neu(),
            vorgabe: None,
            schritte: (FILTER_GLEIT_S * abtastrate) as u32,
        }
    }

    fn vorgabe(typ: ScFilterTyp, frequenz: f64, q: f64, gain_db: f64) -> Vorgabe {
        match typ {
            ScFilterTyp::Tiefpass => Vorgabe::neu(Art::Tiefpass, frequenz, 0.0, q, 2),
            ScFilterTyp::Bandpass => Vorgabe::bandpass(frequenz, q),
            ScFilterTyp::Hochpass => Vorgabe::neu(Art::Hochpass, frequenz, 0.0, q, 2),
            ScFilterTyp::Glocke => Vorgabe::glocke(frequenz, gain_db, q),
            ScFilterTyp::HoehenRegal => Vorgabe::neu(Art::HoehenShelf, frequenz, gain_db, q, 2),
        }
    }

    pub fn einstellen(&mut self, an: bool, typ: ScFilterTyp, frequenz: f64, q: f64, gain_db: f64) {
        let neu = an.then(|| SeitenFilter::vorgabe(typ, frequenz, q, gain_db));
        if neu == self.vorgabe {
            return;
        }
        self.vorgabe = neu;
        let satz = self.satz();
        self.kaskade.ziel(&satz, self.schritte);
    }

    fn satz(&self) -> Satz {
        let mut satz = Satz::DURCHLASS;
        if let Some(v) = &self.vorgabe {
            self.entwerfer.entwerfen(v, &mut satz);
        }
        satz
    }

    pub fn einrasten(&mut self) {
        let satz = self.satz();
        self.kaskade.setzen(&satz);
    }

    #[inline]
    pub fn aktiv(&self) -> bool {
        !self.kaskade.ruht()
    }

    #[inline]
    pub fn prozess(&mut self, l: &mut [f64], r: &mut [f64]) {
        self.kaskade.prozess_stereo(l, r);
    }

    pub fn zuruecksetzen(&mut self) {
        self.kaskade.zuruecksetzen();
    }

    #[cfg(test)]
    pub fn betrag(&self, hz: f64) -> f64 {
        self.kaskade.antwort(hz, self.entwerfer.abtastrate()).betrag()
    }
}

/// Typ-spezifisches Detektor-Voicing (`OSY-72` P2). Bei `Durchlass` kostenlos aus;
/// gleitet beim Typwechsel knackfrei über 30 ms.
#[derive(Clone, Debug)]
pub struct DetektorFilter {
    entwerfer: Entwerfer,
    kaskade: Kaskade,
    voicing: DetektorVoicing,
    schritte: u32,
}

impl DetektorFilter {
    pub fn neu(abtastrate: f64) -> DetektorFilter {
        DetektorFilter {
            entwerfer: Entwerfer::ohne_korrektur(abtastrate),
            kaskade: Kaskade::neu(),
            voicing: DetektorVoicing::Durchlass,
            schritte: (FILTER_GLEIT_S * abtastrate) as u32,
        }
    }

    fn satz(&self) -> Satz {
        let mut satz = Satz::DURCHLASS;
        match self.voicing {
            DetektorVoicing::Durchlass => {}
            DetektorVoicing::TiefenShelf { hz, db } if db.abs() > 0.001 => {
                self.entwerfer.entwerfen(&Vorgabe::neu(Art::TiefenShelf, hz, db, FRAC_1_SQRT_2, 2), &mut satz);
            }
            DetektorVoicing::HoehenShelf { hz, db } if db.abs() > 0.001 => {
                self.entwerfer.entwerfen(&Vorgabe::neu(Art::HoehenShelf, hz, db, FRAC_1_SQRT_2, 2), &mut satz);
            }
            DetektorVoicing::Glocke { hz, db, q } if db.abs() > 0.001 => {
                self.entwerfer.entwerfen(&Vorgabe::glocke(hz, db, q), &mut satz);
            }
            DetektorVoicing::Hochpass { hz } if hz > 1.0 => {
                self.entwerfer.entwerfen(&Vorgabe::neu(Art::Hochpass, hz, 0.0, FRAC_1_SQRT_2, 1), &mut satz);
            }
            _ => {}
        }
        satz
    }

    pub fn einstellen(&mut self, voicing: DetektorVoicing) {
        if voicing == self.voicing {
            return;
        }
        self.voicing = voicing;
        let satz = self.satz();
        self.kaskade.ziel(&satz, self.schritte);
    }

    pub fn einrasten(&mut self) {
        let satz = self.satz();
        self.kaskade.setzen(&satz);
    }

    #[inline]
    pub fn aktiv(&self) -> bool {
        !self.kaskade.ruht()
    }

    #[inline]
    pub fn prozess(&mut self, l: &mut [f64], r: &mut [f64]) {
        self.kaskade.prozess_stereo(l, r);
    }

    pub fn zuruecksetzen(&mut self) {
        self.kaskade.zuruecksetzen();
    }

    #[cfg(test)]
    pub fn betrag(&self, hz: f64) -> f64 {
        self.kaskade.antwort(hz, self.entwerfer.abtastrate()).betrag()
    }
}

/// Subtiles Signalweg-Voicing der 6 Analog-Typen (`OSY-72` P2, Option A): bis zu 3 sanfte
/// Vicanek-TPT-SVF-Abschnitte (HPF, Glocke/Shelf, LP), 0 Samples Latenz, Zero-Alloc, knackfreies
/// 30-ms-Gleiten beim Typwechsel. Für `Klar Digital` (`DURCHLASS`) komplett inaktiv (bitgleich).
#[derive(Clone, Debug)]
pub struct SignalVoicingFilter {
    entwerfer: Entwerfer,
    hp: Kaskade,
    ton: Kaskade,
    lp: Kaskade,
    voicing: SignalVoicing,
    schritte: u32,
}

impl SignalVoicingFilter {
    pub fn neu(abtastrate: f64) -> SignalVoicingFilter {
        SignalVoicingFilter {
            entwerfer: Entwerfer::neu(abtastrate),
            hp: Kaskade::neu(),
            ton: Kaskade::neu(),
            lp: Kaskade::neu(),
            voicing: SignalVoicing::DURCHLASS,
            schritte: (FILTER_GLEIT_S * abtastrate) as u32,
        }
    }

    fn saetze(&self) -> (Satz, Satz, Satz) {
        let mut s_hp = Satz::DURCHLASS;
        if self.voicing.hp_hz > 1.0 {
            self.entwerfer.entwerfen(&Vorgabe::neu(Art::Hochpass, self.voicing.hp_hz, 0.0, FRAC_1_SQRT_2, 1), &mut s_hp);
        }
        let mut s_ton = Satz::DURCHLASS;
        if self.voicing.ton_db.abs() > 0.001 {
            match self.voicing.ton_art {
                SignalTonArt::Aus => {}
                SignalTonArt::Glocke => {
                    self.entwerfer.entwerfen(&Vorgabe::glocke(self.voicing.ton_hz, self.voicing.ton_db, self.voicing.ton_q), &mut s_ton);
                }
                SignalTonArt::HoehenShelf => {
                    self.entwerfer.entwerfen(&Vorgabe::neu(Art::HoehenShelf, self.voicing.ton_hz, self.voicing.ton_db, self.voicing.ton_q, 2), &mut s_ton);
                }
            }
        }
        let mut s_lp = Satz::DURCHLASS;
        if self.voicing.lp_hz > 100.0 {
            self.entwerfer.entwerfen(&Vorgabe::neu(Art::Tiefpass, self.voicing.lp_hz, 0.0, FRAC_1_SQRT_2, 1), &mut s_lp);
        }
        (s_hp, s_ton, s_lp)
    }

    pub fn einstellen(&mut self, voicing: SignalVoicing) {
        if voicing == self.voicing {
            return;
        }
        self.voicing = voicing;
        let (s_hp, s_ton, s_lp) = self.saetze();
        self.hp.ziel(&s_hp, self.schritte);
        self.ton.ziel(&s_ton, self.schritte);
        self.lp.ziel(&s_lp, self.schritte);
    }

    pub fn einrasten(&mut self) {
        let (s_hp, s_ton, s_lp) = self.saetze();
        self.hp.setzen(&s_hp);
        self.ton.setzen(&s_ton);
        self.lp.setzen(&s_lp);
    }

    #[inline]
    pub fn aktiv(&self) -> bool {
        !self.hp.ruht() || !self.ton.ruht() || !self.lp.ruht()
    }

    #[inline]
    pub fn prozess(&mut self, l: &mut [f64], r: &mut [f64]) {
        if !self.hp.ruht() {
            self.hp.prozess_stereo(l, r);
        }
        if !self.ton.ruht() {
            self.ton.prozess_stereo(l, r);
        }
        if !self.lp.ruht() {
            self.lp.prozess_stereo(l, r);
        }
    }

    pub fn zuruecksetzen(&mut self) {
        self.hp.zuruecksetzen();
        self.ton.zuruecksetzen();
        self.lp.zuruecksetzen();
    }

    pub fn beruhigen(&mut self) {
        self.hp.beruhigen(1.0e-12);
        self.ton.beruhigen(1.0e-12);
        self.lp.beruhigen(1.0e-12);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pegel_gleiter_ist_in_ruhe_exakt() {
        let mut p = PegelGleiter::neu(0.01, 48_000.0, 0.0);
        assert_eq!(p.weiter(), 1.0);
        p.ziel(-6.0);
        let mut vor = 1.0;
        for _ in 0..480 {
            let f = p.weiter();
            assert!(f < vor);
            vor = f;
        }
        assert!((vor - 10f64.powf(-0.3)).abs() < 1e-15);
        p.ziel(0.0);
        for _ in 0..480 {
            p.weiter();
        }
        assert_eq!(p.weiter(), 1.0, "0 dB ist genau 1");
    }

    #[test]
    fn seitenfilter_fuenf_arten() {
        let mut f = SeitenFilter::neu(48_000.0);
        assert!(!f.aktiv());
        let db = |x: f64| 20.0 * x.log10();
        f.einstellen(true, ScFilterTyp::Hochpass, 200.0, 0.707, 0.0);
        f.einrasten();
        assert!(f.aktiv());
        assert!((db(f.betrag(200.0)) + 3.0).abs() < 0.1 && db(f.betrag(50.0)) < -23.0 && db(f.betrag(5000.0)).abs() < 0.05);
        f.einstellen(true, ScFilterTyp::Tiefpass, 2000.0, 0.707, 0.0);
        f.einrasten();
        assert!((db(f.betrag(2000.0)) + 3.0).abs() < 0.1 && db(f.betrag(8000.0)) < -23.0 && db(f.betrag(100.0)).abs() < 0.05);
        f.einstellen(true, ScFilterTyp::Bandpass, 1000.0, 2.0, 0.0);
        f.einrasten();
        assert!(db(f.betrag(1000.0)).abs() < 0.05 && db(f.betrag(100.0)) < -20.0 && db(f.betrag(10_000.0)) < -20.0);
        f.einstellen(true, ScFilterTyp::Glocke, 1000.0, 1.0, 12.0);
        f.einrasten();
        assert!((db(f.betrag(1000.0)) - 12.0).abs() < 0.05 && db(f.betrag(50.0)).abs() < 0.2 && db(f.betrag(15_000.0)).abs() < 0.3);
        f.einstellen(true, ScFilterTyp::HoehenRegal, 2000.0, 0.707, -9.0);
        f.einrasten();
        assert!((db(f.betrag(18_000.0)) + 9.0).abs() < 0.2 && db(f.betrag(100.0)).abs() < 0.1 && (db(f.betrag(2000.0)) + 4.5).abs() < 0.3);
        f.einstellen(true, ScFilterTyp::Hochpass, 5000.0, 0.707, 0.0);
        let mut l: Vec<f64> = (0..4800).map(|n| (n as f64 * 0.3).sin()).collect();
        let mut r = l.clone();
        f.prozess(&mut l, &mut r);
        assert!(l.iter().all(|v| v.abs() < 3.0));
        f.einstellen(false, ScFilterTyp::Hochpass, 5000.0, 0.707, 0.0);
        f.prozess(&mut l, &mut r);
        assert!(!f.aktiv());
    }

    #[test]
    fn detektorfilter_arten_und_durchlass() {
        let mut t = DetektorFilter::neu(48_000.0);
        assert!(!t.aktiv());
        let db = |x: f64| 20.0 * x.log10();
        t.einstellen(DetektorVoicing::Hochpass { hz: 75.0 });
        t.einrasten();
        assert!(t.aktiv());
        assert!(db(t.betrag(50.0)) < -4.0 && db(t.betrag(1000.0)).abs() < 0.1);
        t.einstellen(DetektorVoicing::HoehenShelf { hz: 2400.0, db: 4.0 });
        t.einrasten();
        assert!(db(t.betrag(4000.0)) > 2.5 && db(t.betrag(500.0)).abs() < 0.3);
        t.einstellen(DetektorVoicing::Durchlass);
        let (mut l, mut r) = (vec![0.5; 4800], vec![0.5; 4800]);
        t.prozess(&mut l, &mut r);
        assert!(!t.aktiv());
    }
}
