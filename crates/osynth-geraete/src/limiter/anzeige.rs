//! Was der Limiter der Oberfläche zeigt: laufender Verlauf (Eingang, Ausgang, Pegelminderung,
//! Lautheit, Eingang vor der Verstärkung), Spitzen, wahre Spitzen, Lautheit nach BS.1770-4.
//!
//! Der Audio-Thread schreibt, die Oberfläche liest; alles sind Atomics, niemand wartet.
//!
//! ## Verlauf
//! [`Verlauf`] ist ein Ring aus [`VERLAUF_PUNKTE`] Punkten. Jeder Punkt fasst [`Verlauf::PUNKT_S`]
//! Sekunden zusammen (2,5 ms, also 400 Punkte je Sekunde, der Ring reicht gut 20 s). Das
//! genügt für jede Anzeigegeschwindigkeit des Vorbilds: Selbst wenn nur 3 s auf 700 Punkt
//! Breite stehen, kommen bei doppelter Bildschirmdichte noch fast ein Punkt auf jedes Pixel.
//! Die Oberfläche merkt sich den Zähler [`Verlauf::stand`] und holt mit [`Verlauf::lesen_ab`]
//! nur, was neu ist; für eine Anzeige, die länger zurückreicht als der Ring („alles seit dem
//! Öffnen“), sammelt und verdichtet sie selbst.
//!
//! Alle Pegel des Verlaufs gelten für den Ausgang **vor** „1:1 Abhören“ und „Differenz
//! abhören“ (wie das Vorbild: Die Anzeige zeigt, was mit dem eingestellten Deckel herauskäme).
use crate::AtomF32;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

/// Länge des Verlaufs in Punkten
pub const VERLAUF_PUNKTE: usize = 8192;

/// Ein Punkt des Verlaufs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VerlaufPunkt {
    /// größter Betrag am Eingang nach der Verstärkung, linear (1,0 = 0 dBFS; kann weit über 1 liegen)
    pub ein: f32,
    /// größter Betrag am Ausgang, linear (wahre Spitze, wenn True Peak an ist)
    pub aus: f32,
    /// größte Pegelminderung in dB (≥ 0)
    pub minderung_db: f32,
    /// momentane Lautheit (400 ms) in LUFS am Ende des Punkts; unter −100: keine
    pub lufs: f32,
    /// Kurzzeit-Lautheit (3 s) in LUFS am Ende des Punkts
    pub lufs_kurzzeit: f32,
    /// integrierte Lautheit seit dem Zurücksetzen in LUFS am Ende des Punkts
    pub lufs_integriert: f32,
    /// größter Betrag am Eingang **vor** der Verstärkung, linear (wie das Signal ankommt, nach
    /// dem DC-Filter). So zeigt das Vorbild den Eingang; [`VerlaufPunkt::ein`] bleibt der Pegel
    /// nach der Verstärkung.
    pub ein_roh: f32,
}

/// Laufender Verlauf. Siehe die Doku des Moduls.
pub struct Verlauf {
    ein: Box<[AtomF32]>,
    aus: Box<[AtomF32]>,
    minderung_db: Box<[AtomF32]>,
    lufs: Box<[AtomF32]>,
    lufs_kurzzeit: Box<[AtomF32]>,
    lufs_integriert: Box<[AtomF32]>,
    ein_roh: Box<[AtomF32]>,
    zeiger: AtomicU64,
}

impl Verlauf {
    /// Dauer eines Punkts in Sekunden
    pub const PUNKT_S: f64 = 0.0025;

    fn neu(punkte: usize) -> Verlauf {
        let feld = |v: f32| -> Box<[AtomF32]> { (0..punkte).map(|_| AtomF32::neu(v)).collect() };
        Verlauf { ein: feld(0.0), aus: feld(0.0), minderung_db: feld(0.0), lufs: feld(-200.0), lufs_kurzzeit: feld(-200.0), lufs_integriert: feld(-200.0), ein_roh: feld(0.0), zeiger: AtomicU64::new(0) }
    }

    /// Anzahl der Punkte im Ring (0 bei Geräten, die kein Limiter sind)
    pub fn laenge(&self) -> usize {
        self.ein.len()
    }

    /// Audio-Thread: einen Punkt anhängen.
    #[inline]
    pub fn schieben(&self, p: VerlaufPunkt) {
        let lang = self.ein.len();
        if lang == 0 {
            return;
        }
        let n = self.zeiger.load(Ordering::Relaxed);
        let platz = (n % lang as u64) as usize;
        self.ein[platz].setzen(p.ein);
        self.aus[platz].setzen(p.aus);
        self.minderung_db[platz].setzen(p.minderung_db);
        self.lufs[platz].setzen(p.lufs);
        self.lufs_kurzzeit[platz].setzen(p.lufs_kurzzeit);
        self.lufs_integriert[platz].setzen(p.lufs_integriert);
        self.ein_roh[platz].setzen(p.ein_roh);
        self.zeiger.store(n.wrapping_add(1), Ordering::Release);
    }

    /// Zahl der Punkte, die je geschrieben wurden (wächst nur).
    pub fn stand(&self) -> u64 {
        self.zeiger.load(Ordering::Acquire)
    }

    fn punkt(&self, n: u64) -> VerlaufPunkt {
        let platz = (n % self.ein.len() as u64) as usize;
        VerlaufPunkt {
            ein: self.ein[platz].lesen(),
            aus: self.aus[platz].lesen(),
            minderung_db: self.minderung_db[platz].lesen(),
            lufs: self.lufs[platz].lesen(),
            lufs_kurzzeit: self.lufs_kurzzeit[platz].lesen(),
            lufs_integriert: self.lufs_integriert[platz].lesen(),
            ein_roh: self.ein_roh[platz].lesen(),
        }
    }

    /// Oberfläche: alle Punkte ab dem Zähler `ab` (höchstens die letzten [`Verlauf::laenge`])
    /// an `ziel` anhängen, alt → neu. Liefert den neuen Zähler für den nächsten Aufruf.
    pub fn lesen_ab(&self, ab: u64, ziel: &mut Vec<VerlaufPunkt>) -> u64 {
        let ende = self.stand();
        let lang = self.ein.len() as u64;
        if lang == 0 {
            return ende;
        }
        let start = ab.max(ende.saturating_sub(lang)).min(ende);
        ziel.extend((start..ende).map(|n| self.punkt(n)));
        ende
    }

    /// Oberfläche: die letzten `ziel.len()` Punkte, alt → neu; was es noch nicht gibt, ist leer.
    pub fn lesen(&self, ziel: &mut [VerlaufPunkt]) {
        let ende = self.stand();
        let lang = self.ein.len() as u64;
        let n = ziel.len() as u64;
        for (i, z) in ziel.iter_mut().enumerate() {
            // Punkt i gehört zum Zähler ende − n + i
            let nr = (ende + i as u64).checked_sub(n);
            *z = match nr {
                Some(nr) if lang > 0 && ende - nr <= lang => self.punkt(nr),
                _ => VerlaufPunkt { lufs: -200.0, lufs_kurzzeit: -200.0, lufs_integriert: -200.0, ..Default::default() },
            };
        }
    }
}

/// Anzeige des Limiters. Hängt als Feld `limiter` an `osynth_geraete::Anzeige`.
///
/// „Seit dem letzten Lesen“ heißt: Die Oberfläche holt den Wert mit `tauschen(…)` und setzt ihn
/// dabei zurück. „Seit dem Zurücksetzen“ heißt: bis die Oberfläche [`LimiterAnzeige::zuruecksetzen`]
/// aufruft.
pub struct LimiterAnzeige {
    /// laufender Verlauf für die Wellenform-Anzeige
    pub verlauf: Verlauf,
    /// Spitze am Eingang nach der Verstärkung je Kanal, dBFS, seit dem letzten Lesen (`tauschen(-200.0)`)
    pub ein_spitze_db: [AtomF32; 2],
    /// Sample-Spitze am Ausgang je Kanal, dBFS, seit dem letzten Lesen
    pub aus_spitze_db: [AtomF32; 2],
    /// wahre Spitze am Ausgang je Kanal, dBTP, seit dem letzten Lesen
    pub aus_wahre_spitze_db: [AtomF32; 2],
    /// Pegelminderung je Kanal im Augenblick, dB ≥ 0
    pub minderung_db: [AtomF32; 2],
    /// größte Pegelminderung seit dem letzten Lesen, dB ≥ 0 (`tauschen(0.0)`)
    pub minderung_max_db: AtomF32,
    /// größte Pegelminderung seit dem Zurücksetzen, dB ≥ 0
    pub minderung_hoechst_db: AtomF32,
    /// höchste wahre Spitze am Ausgang seit dem Zurücksetzen, dBTP
    pub wahre_spitze_hoechst_db: AtomF32,
    /// höchste Sample-Spitze am Ausgang seit dem Zurücksetzen, dBFS
    pub spitze_hoechst_db: AtomF32,
    /// momentane Lautheit (400 ms), LUFS; unter −100: keine
    pub lufs_momentan: AtomF32,
    /// Kurzzeit-Lautheit (3 s), LUFS
    pub lufs_kurzzeit: AtomF32,
    /// integrierte Lautheit seit dem Zurücksetzen (beide Tore), LUFS
    pub lufs_integriert: AtomF32,
    /// Lautheitsbereich (LRA) seit dem Zurücksetzen, LU
    pub lautheitsbereich_lu: AtomF32,
    /// untere und obere Grenze des Lautheitsbereichs in LUFS (10. und 95. Perzentil der
    /// Kurzzeitwerte); unter −100: es gibt noch keinen Bereich
    pub lautheitsbereich_von_lufs: AtomF32,
    pub lautheitsbereich_bis_lufs: AtomF32,
    /// höchste momentane Lautheit seit dem Zurücksetzen, LUFS
    pub lufs_momentan_hoechst: AtomF32,
    /// höchste Kurzzeit-Lautheit seit dem Zurücksetzen, LUFS
    pub lufs_kurzzeit_hoechst: AtomF32,
    /// K-bewerteter Pegel je Kanal über 400 ms (als Lautheit dieses Kanals allein), LUFS
    pub kanal_momentan: [AtomF32; 2],
    /// Dauer der integrierten Messung seit dem Zurücksetzen, Sekunden
    pub mess_sekunden: AtomF32,
    /// Oberfläche: Lautheitsmessung anhalten (die Werte bleiben stehen)
    pub lautheit_pause: AtomicBool,
    /// gemeldete Latenz in Samples
    pub latenz_samples: AtomicU32,
    /// Faktor der Überabtastung, mit dem gerade gerechnet wird (1 = aus)
    pub faktor: AtomicU32,
    /// die Sidechain löst gerade aus (Schalter an und eine Quelle liegt an)
    pub sidechain_aktiv: AtomicBool,
    /// Zähler: Die Oberfläche erhöht ihn, der Audio-Thread setzt daraufhin die Messung zurück
    ruecksetzen: AtomicU32,
}

impl LimiterAnzeige {
    /// `mit_verlauf`: Ring anlegen (nur für den Limiter; andere Geräte tragen das Feld leer mit)
    pub(crate) fn neu(mit_verlauf: bool) -> LimiterAnzeige {
        let leer = || AtomF32::neu(-200.0);
        LimiterAnzeige {
            verlauf: Verlauf::neu(if mit_verlauf { VERLAUF_PUNKTE } else { 0 }),
            ein_spitze_db: [leer(), leer()],
            aus_spitze_db: [leer(), leer()],
            aus_wahre_spitze_db: [leer(), leer()],
            minderung_db: [AtomF32::neu(0.0), AtomF32::neu(0.0)],
            minderung_max_db: AtomF32::neu(0.0),
            minderung_hoechst_db: AtomF32::neu(0.0),
            wahre_spitze_hoechst_db: leer(),
            spitze_hoechst_db: leer(),
            lufs_momentan: leer(),
            lufs_kurzzeit: leer(),
            lufs_integriert: leer(),
            lautheitsbereich_lu: AtomF32::neu(0.0),
            lautheitsbereich_von_lufs: leer(),
            lautheitsbereich_bis_lufs: leer(),
            lufs_momentan_hoechst: leer(),
            lufs_kurzzeit_hoechst: leer(),
            kanal_momentan: [leer(), leer()],
            mess_sekunden: AtomF32::neu(0.0),
            lautheit_pause: AtomicBool::new(false),
            latenz_samples: AtomicU32::new(0),
            faktor: AtomicU32::new(1),
            sidechain_aktiv: AtomicBool::new(false),
            ruecksetzen: AtomicU32::new(0),
        }
    }

    /// Oberfläche: integrierte Lautheit, Lautheitsbereich und alle Höchstwerte neu beginnen.
    /// Wirkt mit dem nächsten Block des Audio-Threads.
    pub fn zuruecksetzen(&self) {
        self.ruecksetzen.fetch_add(1, Ordering::Release);
    }

    /// Stand des Rücksetz-Zählers: wächst mit jedem [`LimiterAnzeige::zuruecksetzen`]. Der
    /// Audio-Thread vergleicht ihn je Block; Tests lesen daran ab, ob zurückgesetzt wurde.
    #[inline]
    pub fn ruecksetz_stand(&self) -> u32 {
        self.ruecksetzen.load(Ordering::Acquire)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verlauf_liefert_neues_in_der_richtigen_reihenfolge() {
        let v = Verlauf::neu(8);
        let mut ziel = Vec::new();
        assert_eq!(v.lesen_ab(0, &mut ziel), 0);
        assert!(ziel.is_empty());
        for i in 0..5 {
            v.schieben(VerlaufPunkt { ein: i as f32, lufs: -23.0, ..Default::default() });
        }
        let stand = v.lesen_ab(0, &mut ziel);
        assert_eq!(stand, 5);
        assert_eq!(ziel.iter().map(|p| p.ein as u32).collect::<Vec<_>>(), vec![0, 1, 2, 3, 4]);
        // nur das Neue
        for i in 5..7 {
            v.schieben(VerlaufPunkt { ein: i as f32, ..Default::default() });
        }
        ziel.clear();
        assert_eq!(v.lesen_ab(stand, &mut ziel), 7);
        assert_eq!(ziel.iter().map(|p| p.ein as u32).collect::<Vec<_>>(), vec![5, 6]);
        // mehr als der Ring fasst: nur die letzten acht
        for i in 7..30 {
            v.schieben(VerlaufPunkt { ein: i as f32, ..Default::default() });
        }
        ziel.clear();
        assert_eq!(v.lesen_ab(0, &mut ziel), 30);
        assert_eq!(ziel.iter().map(|p| p.ein as u32).collect::<Vec<_>>(), (22..30).collect::<Vec<_>>());
        // festes Fenster: die letzten vier, und ein Fenster, das weiter zurückreicht als der Ring
        let mut fenster = [VerlaufPunkt::default(); 4];
        v.lesen(&mut fenster);
        assert_eq!(fenster.iter().map(|p| p.ein as u32).collect::<Vec<_>>(), vec![26, 27, 28, 29]);
        let mut gross = [VerlaufPunkt::default(); 12];
        v.lesen(&mut gross);
        assert_eq!(gross[..4].iter().map(|p| p.lufs).collect::<Vec<_>>(), vec![-200.0; 4]);
        assert_eq!(gross[4..].iter().map(|p| p.ein as u32).collect::<Vec<_>>(), (22..30).collect::<Vec<_>>());
    }

    #[test]
    fn leerer_verlauf_tut_nichts() {
        let a = LimiterAnzeige::neu(false);
        a.verlauf.schieben(VerlaufPunkt::default());
        assert_eq!(a.verlauf.stand(), 0);
        let mut ziel = Vec::new();
        a.verlauf.lesen_ab(0, &mut ziel);
        assert!(ziel.is_empty());
        let mut fenster = [VerlaufPunkt::default(); 3];
        a.verlauf.lesen(&mut fenster);
        a.zuruecksetzen();
        assert_eq!(a.ruecksetz_stand(), 1);
    }
}
