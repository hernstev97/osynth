//! Naht zu den Bausteinen von Paket Q: Parameter-Glättung ([`crate::bausteine::glaettung`]) und
//! Filter ohne Cramping ([`crate::bausteine::filter`]).
//!
//! Der Rechenkern spricht Glättung und Sidechain-Filter nur über die Typen dieser Datei an.
//! Hier steht nichts Eigenes außer dem Zuschnitt auf den Kompressor:
//!
//! * [`Gleiter`] ist die lineare Rampe des Bausteins.
//! * [`PegelGleiter`] ist eine Rampe in dB mit dem linearen Faktor dazu (in Ruhe exakt).
//! * [`SeitenFilter`] bildet die fünf Filterarten der Sidechain auf den Filter-Baustein ab.
//! * [`Tiefenregal`] ist das Tiefen-Shelf im Detektorweg (Bassgewichtung der Schaltungstypen).
//!
//! Die Filter liegen nur im Detektorweg (und beim Abhören am Ausgang), nie im Nutzsignal.
use crate::bausteine::filter::{Art, Entwerfer, Kaskade, Satz, Vorgabe};
use crate::bausteine::glaettung::{Rampe, db_zu_faktor};
use osynth_modell::ScFilterTyp;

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

    /// linearer Faktor für das nächste Sample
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

/// Sidechain-Filter des Kompressors: Tiefpass, Bandpass, Hochpass (je 12 dB/Oktave), Glocke,
/// Höhen-Shelf. Gain wirkt nur bei Glocke und Höhen-Shelf. Die Flankensteilheit des Vorbilds
/// ist nicht belegt; 12 dB/Oktave ist eine **Annahme**.
///
/// Ausgeschaltet ist das Filter ein Durchlass ohne Rechenkosten; Ein- und Ausschalten und jede
/// Änderung gleiten (die Koeffizienten laufen in 30 ms zum neuen Satz).
#[derive(Clone, Debug)]
pub struct SeitenFilter {
    entwerfer: Entwerfer,
    kaskade: Kaskade,
    /// zuletzt verlangte Einstellung (`None` = aus)
    vorgabe: Option<Vorgabe>,
    schritte: u32,
}

impl SeitenFilter {
    pub fn neu(abtastrate: f64) -> SeitenFilter {
        SeitenFilter { entwerfer: Entwerfer::neu(abtastrate), kaskade: Kaskade::neu(), vorgabe: None, schritte: (FILTER_GLEIT_S * abtastrate) as u32 }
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

    /// Einstellung übernehmen; `an = false` schaltet das Filter (gleitend) aus. Rechnet nur
    /// bei einer Änderung neu, ohne Speicherreservierung.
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

    /// Muss gerechnet werden (an oder noch am Ausgleiten)?
    #[inline]
    pub fn aktiv(&self) -> bool {
        !self.kaskade.ruht()
    }

    /// Einen Block an Ort und Stelle filtern.
    #[inline]
    pub fn prozess(&mut self, l: &mut [f64], r: &mut [f64]) {
        self.kaskade.prozess_stereo(l, r);
    }

    pub fn zuruecksetzen(&mut self) {
        self.kaskade.zuruecksetzen();
    }

    /// Betrag bei der Frequenz `hz` (des Ziels; für Tests)
    #[cfg(test)]
    pub fn betrag(&self, hz: f64) -> f64 {
        self.kaskade.antwort(hz, self.entwerfer.abtastrate()).betrag()
    }
}

/// Tiefen-Shelf zweiter Ordnung im Detektorweg (Bassgewichtung der Schaltungstypen). Bei 0 dB
/// ein Durchlass ohne Rechenkosten; der Hub gleitet beim Typwechsel.
#[derive(Clone, Debug)]
pub struct Tiefenregal {
    entwerfer: Entwerfer,
    kaskade: Kaskade,
    hz: f64,
    db: f64,
    schritte: u32,
}

impl Tiefenregal {
    pub fn neu(abtastrate: f64) -> Tiefenregal {
        Tiefenregal { entwerfer: Entwerfer::ohne_korrektur(abtastrate), kaskade: Kaskade::neu(), hz: 150.0, db: 0.0, schritte: (FILTER_GLEIT_S * abtastrate) as u32 }
    }

    fn satz(&self) -> Satz {
        let mut satz = Satz::DURCHLASS;
        if self.db != 0.0 {
            self.entwerfer.entwerfen(&Vorgabe::neu(Art::TiefenShelf, self.hz, self.db, std::f64::consts::FRAC_1_SQRT_2, 2), &mut satz);
        }
        satz
    }

    pub fn einstellen(&mut self, hz: f64, db: f64) {
        if hz == self.hz && db == self.db {
            return;
        }
        (self.hz, self.db) = (hz, db);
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
        // Fahrt der Frequenz bleibt stabil; ausschalten gleitet zum Durchlass und ruht dann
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
    fn tiefenregal_hebt_nur_die_tiefen() {
        let mut t = Tiefenregal::neu(48_000.0);
        assert!(!t.aktiv());
        t.einstellen(150.0, 4.0);
        assert!(t.aktiv());
        t.einrasten();
        let db = |x: f64| 20.0 * x.log10();
        assert!((db(t.betrag(10.0)) - 4.0).abs() < 0.15, "{}", db(t.betrag(10.0)));
        assert!((db(t.betrag(150.0)) - 2.0).abs() < 0.2);
        assert!(db(t.betrag(5000.0)).abs() < 0.05);
        t.einstellen(150.0, 0.0);
        let (mut l, mut r) = (vec![0.5; 4800], vec![0.5; 4800]);
        t.prozess(&mut l, &mut r);
        assert!(!t.aktiv());
    }
}
