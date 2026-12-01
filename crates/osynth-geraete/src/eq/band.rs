//! Ein Band des Kanal-EQ: Einstellungen mit Glättung, Filterkaskade, Dynamik und die Blende
//! beim Umbau (an/aus, Art, Flanke, Kanal).
use super::dynamik::{DynEinstellung, Dynamik};
use super::{BLENDE_S, GLEITZEIT_S, TAKT};
use crate::bausteine::filter::{Art, Entwerfer, Kaskade, Satz, Vorgabe};
use crate::bausteine::glaettung::{LogRampe, Rampe};
use osynth_modell::{DynQuelle, EQ_FLANKEN, EqKanal, EqTyp};

/// Filterart des Modells → Filterart der Bausteine.
pub fn art(typ: EqTyp) -> Art {
    match typ {
        EqTyp::Glocke => Art::Glocke,
        EqTyp::TiefenRegal => Art::TiefenShelf,
        EqTyp::HoehenRegal => Art::HoehenShelf,
        EqTyp::Hochpass => Art::Hochpass,
        EqTyp::Tiefpass => Art::Tiefpass,
        EqTyp::Kerbe => Art::Kerbe,
        EqTyp::Bandpass => Art::Bandpass,
        EqTyp::Kippe => Art::Kippe,
    }
}

/// Was die Filter-Bausteine für ein Band des Modells entwerfen sollen, mit dem Gain `gain_db`
/// (statt `band.gain_db`, wie in [`super::soll::band_antwort`]). Für Messungen und Werkzeuge.
pub fn vorgabe(band: &osynth_modell::EqBand, gain_db: f64) -> Vorgabe {
    Vorgabe::neu(art(band.typ), band.frequenz, gain_db, band.q, band.ordnung())
}

/// Aufbau eines Bands: Ändert er sich, wird das Band kurz aus- und wieder eingeblendet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Aufbau {
    typ: EqTyp,
    ordnung: usize,
    kanal: EqKanal,
}

/// Woher ein Band sein Signal und die Quelle seines Detektors bekommt (ein Stück des Blocks).
pub struct Stueck<'a> {
    pub l: &'a mut [f64],
    pub r: &'a mut [f64],
    /// Eingang des EQ (vor allen Bändern), wenn ein Band ihn braucht
    pub eigen: Option<(&'a [f64], &'a [f64])>,
    /// externe Sidechain, wenn eine anliegt
    pub sidechain: Option<(&'a [f64], &'a [f64])>,
}

pub struct Band {
    // --- Einstellungen (Ziel) ---
    pub benutzt: bool,
    pub an: bool,
    typ: EqTyp,
    ordnung: usize,
    kanal: EqKanal,
    frequenz: LogRampe,
    gain: Rampe,
    q: LogRampe,
    /// Dynamik in dB, geglättet (damit das Ein- und Ausschalten der Dynamik nicht springt)
    dynamik_db: Rampe,
    pub dyn_e: DynEinstellung,
    pub dyn_quelle: DynQuelle,
    // --- Lauf ---
    /// Aufbau, mit dem das Band gerade rechnet (`None` = Band ruht)
    lauf: Option<Aufbau>,
    /// Anteil des bearbeiteten Signals, 0 … 1 (Blende beim Umbau), je Sample
    mix: Rampe,
    kaskade: Kaskade,
    satz: Satz,
    dynamik: Dynamik,
    /// zuletzt entworfen für (Frequenz, wirksamer Gain, Q)
    entworfen: (f64, f64, f64),
    /// Versatz durch die Dynamik im Augenblick, dB (schon mit der Skalierung)
    versatz_db: f64,
    /// Der Detektor läuft
    dynamik_aktiv: bool,
}

impl Band {
    pub fn neu(abtastrate: f64) -> Band {
        let takt_rate = abtastrate / TAKT as f64;
        Band {
            benutzt: false,
            an: true,
            typ: EqTyp::Glocke,
            ordnung: 2,
            kanal: EqKanal::Stereo,
            frequenz: LogRampe::neu(1000.0, GLEITZEIT_S, takt_rate),
            gain: Rampe::neu(0.0, GLEITZEIT_S, takt_rate),
            q: LogRampe::neu(1.0, GLEITZEIT_S, takt_rate),
            dynamik_db: Rampe::neu(0.0, GLEITZEIT_S, takt_rate),
            dyn_e: DynEinstellung { dynamik_db: 0.0, schwelle_db: -30.0, schwelle_auto: true, attack_ms: 20.0, release_ms: 150.0 },
            dyn_quelle: DynQuelle::Eigen,
            lauf: None,
            mix: Rampe::neu(0.0, BLENDE_S, abtastrate),
            kaskade: Kaskade::neu(),
            satz: Satz::DURCHLASS,
            dynamik: Dynamik::neu(),
            entworfen: (0.0, 0.0, 0.0),
            versatz_db: 0.0,
            dynamik_aktiv: false,
        }
    }

    pub fn typ(&mut self, typ: EqTyp) {
        self.typ = typ;
    }

    /// Flanke als Stufe des Parameters (Index in `EQ_FLANKEN`).
    pub fn flanke(&mut self, stufe: usize) {
        let db = EQ_FLANKEN[stufe.min(EQ_FLANKEN.len() - 1)];
        self.ordnung = ((db as usize + 3) / 6).clamp(1, 16);
    }

    pub fn kanal(&mut self, kanal: EqKanal) {
        self.kanal = kanal;
    }

    pub fn frequenz(&mut self, hz: f64) {
        self.frequenz.ziel(hz);
    }

    pub fn gain(&mut self, db: f64) {
        self.gain.ziel(db);
    }

    pub fn q(&mut self, q: f64) {
        self.q.ziel(q);
    }

    pub fn dynamik(&mut self, db: f64) {
        self.dynamik_db.ziel(db);
    }

    /// Soll das Band wirken?
    fn soll_an(&self) -> bool {
        self.benutzt && self.an
    }

    fn aufbau(&self) -> Aufbau {
        Aufbau { typ: self.typ, ordnung: self.ordnung, kanal: self.kanal }
    }

    /// Ruht das Band ganz (kein Takt, keine Rechenzeit)?
    #[inline]
    pub fn ruht(&self) -> bool {
        self.lauf.is_none() && !self.soll_an()
    }

    /// Ist das Band dynamisch (mit dem Aufbau, der gerade rechnet)?
    #[inline]
    fn dynamisch(&self) -> bool {
        (self.dynamik_db.wert() != 0.0 || self.dynamik_db.ziel_wert() != 0.0) && self.lauf.is_some_and(|a| a.typ.kann_dynamik())
    }

    /// Braucht das Band in diesem Block eine Quelle für seinen Detektor, und welche? (Großzügig:
    /// auch wenn die Dynamik erst in diesem Block anläuft.)
    pub fn braucht_quelle(&self) -> Option<DynQuelle> {
        let dyn_an = self.dynamik_db.wert() != 0.0 || self.dynamik_db.ziel_wert() != 0.0;
        (dyn_an && (self.typ.kann_dynamik() || self.lauf.is_some_and(|a| a.typ.kann_dynamik()))).then_some(self.dyn_quelle)
    }

    /// Versatz durch die Dynamik im Augenblick in dB.
    pub fn versatz_db(&self) -> f64 {
        self.versatz_db
    }

    /// Zahl der Abschnitte zweiter Ordnung, die gerade rechnen.
    pub fn abschnitte(&self) -> usize {
        self.kaskade.abschnitte()
    }

    fn vorgabe(&self, a: Aufbau, gain_db: f64) -> Vorgabe {
        Vorgabe::neu(art(a.typ), self.frequenz.wert(), gain_db, self.q.wert(), a.ordnung)
    }

    /// Wirksamer Gain: (eingestellter Gain + Dynamik) · Skalierung.
    fn gain_wirksam(&self, skalierung: f64, versatz_roh: f64) -> f64 {
        ((self.gain.wert() + versatz_roh) * skalierung).clamp(-90.0, 90.0)
    }

    /// Band mit dem Ziel-Aufbau neu aufsetzen (Zustände leer).
    fn aufsetzen(&mut self, e: &Entwerfer, detektor: &Entwerfer, skalierung: f64, abtastrate: f64) {
        let a = self.aufbau();
        self.lauf = Some(a);
        self.dynamik.zuruecksetzen();
        self.dynamik_aktiv = false;
        self.versatz_db = 0.0;
        let g = self.gain_wirksam(skalierung, 0.0);
        e.entwerfen(&self.vorgabe(a, g), &mut self.satz);
        self.entworfen = (self.frequenz.wert(), g, self.q.wert());
        self.kaskade.setzen(&Satz::DURCHLASS);
        self.kaskade.setzen(&self.satz);
        if self.dynamisch() {
            self.dynamik.filter_anpassen(detektor, a.typ, self.frequenz.wert(), self.q.wert(), TAKT as u32, abtastrate / TAKT as f64, true);
            self.dynamik_aktiv = true;
        }
    }

    /// Alles sofort auf die Einstellungen setzen (ohne Gleiten und Blenden).
    pub fn einrasten(&mut self, e: &Entwerfer, detektor: &Entwerfer, skalierung: f64, abtastrate: f64) {
        self.frequenz.einrasten();
        self.gain.einrasten();
        self.q.einrasten();
        self.dynamik_db.einrasten();
        if self.soll_an() {
            self.aufsetzen(e, detektor, skalierung, abtastrate);
            self.mix.setzen(1.0);
        } else {
            self.lauf = None;
            self.kaskade.setzen(&Satz::DURCHLASS);
            self.mix.setzen(0.0);
            self.versatz_db = 0.0;
        }
    }

    /// Filter- und Detektorzustand löschen, Einstellungen bleiben.
    pub fn zuruecksetzen(&mut self) {
        self.kaskade.zuruecksetzen();
        self.dynamik.zuruecksetzen();
        self.versatz_db = 0.0;
    }

    /// Im Takt (alle [`TAKT`] Samples): Umbau, Glättung, Dynamik, Koeffizienten.
    pub fn takt(&mut self, e: &Entwerfer, detektor: &Entwerfer, skalierung: f64, abtastrate: f64) {
        let takt_rate = abtastrate / TAKT as f64;
        // --- Umbau ---
        let soll = self.soll_an();
        match self.lauf {
            None => {
                if !soll {
                    return;
                }
                // Das Band erscheint: Es beginnt mit seinen Einstellungen, ohne von alten Werten
                // herzugleiten, und blendet ein.
                self.frequenz.einrasten();
                self.gain.einrasten();
                self.q.einrasten();
                self.dynamik_db.einrasten();
                self.aufsetzen(e, detektor, skalierung, abtastrate);
                self.mix.setzen(0.0);
                self.mix.ziel(1.0);
                return;
            }
            Some(a) => {
                if !soll || a != self.aufbau() {
                    self.mix.ziel(0.0);
                    if self.mix.wert() == 0.0 && !self.mix.laeuft() {
                        if soll {
                            self.aufsetzen(e, detektor, skalierung, abtastrate);
                            self.mix.ziel(1.0);
                        } else {
                            self.lauf = None;
                            self.kaskade.setzen(&Satz::DURCHLASS);
                            self.versatz_db = 0.0;
                        }
                        return;
                    }
                } else {
                    self.mix.ziel(1.0);
                }
            }
        }
        let Some(a) = self.lauf else { return };
        // --- Glättung ---
        let f = self.frequenz.weiter();
        let q = self.q.weiter();
        self.gain.weiter();
        self.dyn_e.dynamik_db = self.dynamik_db.weiter();
        // --- Dynamik ---
        let mut versatz_roh = 0.0;
        if self.dynamisch() {
            self.dynamik.filter_anpassen(detektor, a.typ, f, q, TAKT as u32, takt_rate, false);
            self.dynamik_aktiv = true;
            versatz_roh = self.dynamik.takt(&self.dyn_e, takt_rate);
        } else if self.dynamik_aktiv {
            self.dynamik.zuruecksetzen();
            self.dynamik_aktiv = false;
        }
        self.versatz_db = versatz_roh * skalierung;
        // --- Koeffizienten ---
        let g = self.gain_wirksam(skalierung, versatz_roh);
        if (f, g, q) != self.entworfen {
            self.entworfen = (f, g, q);
            e.entwerfen(&self.vorgabe(a, g), &mut self.satz);
            self.kaskade.ziel(&self.satz, TAKT as u32);
        }
    }

    /// Ein Stück (höchstens [`TAKT`] Samples) rechnen.
    #[inline]
    pub fn rechnen(&mut self, s: &mut Stueck) {
        let Some(a) = self.lauf else { return };
        let n = s.l.len();
        if self.dynamisch() {
            let quelle = match (self.dyn_quelle, s.sidechain, s.eigen) {
                (DynQuelle::Sidechain, Some(sc), _) => Some(sc),
                (_, _, Some(e)) => Some(e),
                _ => None,
            };
            if let Some((ql, qr)) = quelle {
                self.dynamik.hoeren(ql, qr, a.kanal);
            }
        }
        let voll = self.mix.wert() == 1.0 && !self.mix.laeuft();
        if self.kaskade.ruht() {
            // Durchlass (z. B. Glocke mit 0 dB): nichts rechnen, die Blende läuft weiter
            if !voll {
                for _ in 0..n {
                    self.mix.weiter();
                }
            }
            return;
        }
        match a.kanal {
            EqKanal::Stereo => {
                if voll {
                    self.kaskade.prozess_stereo(s.l, s.r);
                } else {
                    let mut tl = [0.0; TAKT];
                    let mut tr = [0.0; TAKT];
                    tl[..n].copy_from_slice(s.l);
                    tr[..n].copy_from_slice(s.r);
                    self.kaskade.prozess_stereo(&mut tl[..n], &mut tr[..n]);
                    for i in 0..n {
                        let m = self.mix.weiter();
                        s.l[i] += (tl[i] - s.l[i]) * m;
                        s.r[i] += (tr[i] - s.r[i]) * m;
                    }
                }
            }
            EqKanal::Links | EqKanal::Rechts => {
                let x = if a.kanal == EqKanal::Links { &mut *s.l } else { &mut *s.r };
                if voll {
                    self.kaskade.prozess_mono(x);
                } else {
                    let mut t = [0.0; TAKT];
                    t[..n].copy_from_slice(x);
                    self.kaskade.prozess_mono(&mut t[..n]);
                    for i in 0..n {
                        x[i] += (t[i] - x[i]) * self.mix.weiter();
                    }
                }
            }
            EqKanal::Mitte | EqKanal::Seite => {
                // Mitte = (L + R)/2, Seite = (L − R)/2. Zurück kommt nur die Änderung, die das
                // Filter an diesem Anteil macht: Der andere Anteil bleibt Bit für Bit, wie er war.
                let vz = if a.kanal == EqKanal::Mitte { 1.0 } else { -1.0 };
                let mut t = [0.0; TAKT];
                let mut roh = [0.0; TAKT];
                for i in 0..n {
                    roh[i] = 0.5 * (s.l[i] + vz * s.r[i]);
                }
                t[..n].copy_from_slice(&roh[..n]);
                self.kaskade.prozess_mono(&mut t[..n]);
                for i in 0..n {
                    let m = if voll { 1.0 } else { self.mix.weiter() };
                    let d = (t[i] - roh[i]) * m;
                    s.l[i] += d;
                    s.r[i] += vz * d;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eq::soll;
    use osynth_modell::EqBand;

    #[test]
    fn vorgabe_der_bausteine_ist_die_soll_kurve() {
        // Die Filter-Bausteine entwerfen nach ihrer eigenen Fassung der Soll-Formeln; sie muss
        // mit `eq::soll` (dem Vertrag für die Oberfläche) übereinstimmen.
        for typ in EqTyp::ALLE {
            for flanke in EQ_FLANKEN {
                for (gain, q) in [(7.5, 0.4), (-11.0, 3.0), (0.0, 0.71)] {
                    let b = EqBand { typ, gain_db: gain, q, flanke, ..EqBand::neu(0, 730.0) };
                    for f in [20.0, 300.0, 729.0, 1500.0, 19_000.0] {
                        let (a, s) = (vorgabe(&b, gain).soll(f), soll::band_antwort(&b, gain, f));
                        let d = ((a.re - s.re).powi(2) + (a.im - s.im).powi(2)).sqrt();
                        assert!(d < 1e-9 * (1.0 + s.betrag()), "{typ:?} {flanke} {gain} {q} bei {f}: {a:?} statt {s:?}");
                    }
                }
            }
        }
    }
}
