//! Ein Band des Kanal-EQ: Einstellungen mit Glättung, Filterkaskade, Dynamik, die Blende beim
//! Ein- und Ausschalten und die Überblendung beim Umbau (Art, Flanke, Kanal).
//!
//! # Umbau ohne Lücke (ge-17)
//! Wechselt der [`Aufbau`] eines laufenden Bands, rechnen altes und neues Filter
//! [`UEBERBLENDE_S`] lang nebeneinander auf demselben Eingang, und das Band blendet von der
//! Wirkung des alten auf die des neuen über. Das Band wirkt also durchgehend; nur in dieser
//! Zeit kostet es die doppelte Rechenzeit. Beide Kaskaden gehören von Anfang an zum Band
//! (kein Speicher im Audio-Thread).
//!
//! * **Altes Filter:** läuft mit seinen letzten Koeffizienten aus (auch dem letzten Versatz
//!   der Dynamik), es folgt den Reglern nicht mehr.
//! * **Neues Filter:** beginnt mit den Zielwerten von Frequenz, Gain, Q und Dynamik (die
//!   Überblendung ist die Glättung) und mit leerem Zustand. Sein Einschwingen fällt in den
//!   Anfang der Blende, wo es noch kaum Gewicht hat ([`gewicht`]). Gemessen ist das besser als
//!   ein Start auf dem Augenblickswert des Signals, der bei Tönen über der Bandfrequenz einen
//!   Stoß macht (Messbericht, Abschnitt „Umbau“). Ein tiefes, steiles Filter schwingt länger
//!   ein, als die Blende dauert; das war auch vorher so und ginge nur mit einem Vorlauf aus
//!   gespeichertem Signal weg.
//! * **Blende:** Summe der Gewichte 1 (beide Filter rechnen dasselbe Signal, ihre Ausgänge
//!   sind verwandt; so wird es nie lauter als das lautere der beiden). Wo sich die Phasen der
//!   beiden Filter stark unterscheiden (nahe der Eckfrequenz bei großem Wechsel der Flanke),
//!   liegt der Pegel in der Mitte der Blende kurz darunter.
//! * **Zweiter Umbau während der Blende:** wartet, bis sie fertig ist, und beginnt dann vom
//!   gerade erreichten Filter aus; es zählt der letzte Stand. So rechnen nie mehr als zwei
//!   Filter, und nichts springt. Solange er wartet, behält das laufende Filter seine Werte
//!   von Frequenz, Gain und Q (die neuen gehören schon zum nächsten Filter).
//! * **Dynamik:** Detektor und Regelung laufen weiter, der Versatz des Bands bleibt stehen
//!   und folgt von dort dem Pegel. Hört der Detektor nach dem Umbau etwas anderes (andere
//!   Filterart, anderer Kanalweg), lernt die automatische Schwelle neu.
//! * **Kanalweg:** Jedes der beiden Filter rechnet auf seinem eigenen Weg (Stereo, Links,
//!   Rechts, Mitte, Seite); überblendet wird, was sie am linken und rechten Kanal ändern.
use super::dynamik::{DynEinstellung, Dynamik};
use super::{BLENDE_S, GLEITZEIT_S, TAKT, UEBERBLENDE_S};
use crate::bausteine::filter::{Art, Entwerfer, Kaskade, Satz, Vorgabe};
use crate::bausteine::glaettung::{LogRampe, Rampe};
use osynth_modell::{DynQuelle, EQ_FLANKEN, EQ_STAND, EQ_STAND_R521, EqKanal, EqTyp, eq_wirksame_flanke};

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
        EqTyp::KippRegal => Art::KippShelf,
        EqTyp::FlachKippe => Art::FlachKippe,
        EqTyp::Allpass => Art::Allpass,
    }
}

/// Was die Filter-Bausteine für ein Band des Modells entwerfen sollen, mit dem Gain `gain_db`
/// (statt `band.gain_db`, wie in [`super::soll::band_antwort`]). Für Messungen und Werkzeuge.
pub fn vorgabe(band: &osynth_modell::EqBand, gain_db: f64) -> Vorgabe {
    if band.stand == EQ_STAND_R521 {
        Vorgabe::neu(art(band.typ), band.frequenz, gain_db, band.q, band.ordnung())
    } else {
        Vorgabe::form(art(band.typ), band.frequenz, gain_db, band.q, band.ordnung(), band.ist_steilwand())
    }
}

/// Aufbau eines Bands: Ändert er sich, überblendet das Band vom alten auf das neue Filter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Aufbau {
    typ: EqTyp,
    ordnung: usize,
    kanal: EqKanal,
    steilwand: bool,
    /// Rechenstand bis r521 ([`osynth_modell::EqBand::stand`])
    alt: bool,
}

/// Gewicht des neuen Filters beim Stand `u` (0 … 1) der Überblendung; das alte hat `1 − w`.
/// Weicher Anfang und weiches Ende (Steigung 0): Die Hüllkurve hat keinen Knick, und das neue
/// Filter hat die ersten Millisekunden fast kein Gewicht, während es einschwingt.
#[inline]
pub fn gewicht(u: f64) -> f64 {
    u * u * (3.0 - 2.0 * u)
}

/// Was ein Filter auf dem Kanalweg `kanal` am linken und rechten Kanal ändert (Ausgang minus
/// Eingang), für ein Stück von höchstens [`TAKT`] Samples.
#[inline]
fn aenderung(kaskade: &mut Kaskade, kanal: EqKanal, l: &[f64], r: &[f64], dl: &mut [f64; TAKT], dr: &mut [f64; TAKT]) {
    let n = l.len();
    if kaskade.ruht() {
        dl[..n].fill(0.0);
        dr[..n].fill(0.0);
        return;
    }
    match kanal {
        EqKanal::Stereo => {
            dl[..n].copy_from_slice(l);
            dr[..n].copy_from_slice(r);
            kaskade.prozess_stereo(&mut dl[..n], &mut dr[..n]);
            for i in 0..n {
                dl[i] -= l[i];
                dr[i] -= r[i];
            }
        }
        EqKanal::Links => {
            dl[..n].copy_from_slice(l);
            kaskade.prozess_mono(&mut dl[..n]);
            for i in 0..n {
                dl[i] -= l[i];
            }
            dr[..n].fill(0.0);
        }
        EqKanal::Rechts => {
            dr[..n].copy_from_slice(r);
            kaskade.prozess_mono(&mut dr[..n]);
            for i in 0..n {
                dr[i] -= r[i];
            }
            dl[..n].fill(0.0);
        }
        EqKanal::Mitte | EqKanal::Seite => {
            let vz = if kanal == EqKanal::Mitte { 1.0 } else { -1.0 };
            let mut roh = [0.0; TAKT];
            for i in 0..n {
                roh[i] = 0.5 * (l[i] + vz * r[i]);
            }
            dl[..n].copy_from_slice(&roh[..n]);
            kaskade.prozess_mono(&mut dl[..n]);
            for i in 0..n {
                dl[i] -= roh[i];
                dr[i] = vz * dl[i];
            }
        }
    }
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
    /// eingestellte Flanke in dB je Oktave
    flanke_db: u32,
    steilwand: bool,
    /// Rechenstand ([`osynth_modell::EqBand::stand`]); ein neu angelegtes Band hat den aktuellen
    stand: u8,
    kanal: EqKanal,
    frequenz: LogRampe,
    gain: Rampe,
    q: LogRampe,
    /// Dynamik in dB, geglättet (damit das Ein- und Ausschalten der Dynamik nicht springt)
    dynamik_db: Rampe,
    pub dyn_e: DynEinstellung,
    pub dyn_quelle: DynQuelle,
    /// Q2 (OSY-59): Die Dynamik dieses Bands rechnet ein anderer Baustein (`eq::bandregler`,
    /// `eq::spektral`); das Band selbst bleibt statisch.
    pub dyn_fremd: bool,
    // --- Lauf ---
    /// Aufbau, mit dem das Band gerade rechnet (`None` = Band ruht)
    lauf: Option<Aufbau>,
    /// Anteil des bearbeiteten Signals, 0 … 1 (Blende beim Ein- und Ausschalten), je Sample
    mix: Rampe,
    kaskade: Kaskade,
    satz: Satz,
    /// Aufbau des alten Filters, solange ein Umbau überblendet (`None` = kein Umbau)
    alt: Option<Aufbau>,
    /// das alte Filter: läuft mit seinen letzten Koeffizienten aus
    kaskade_alt: Kaskade,
    /// Stand der Überblendung, 0 (nur das alte Filter) … 1 (nur das neue), je Sample
    ueber: Rampe,
    dynamik: Dynamik,
    /// zuletzt entworfen für (Frequenz, wirksamer Gain, Q)
    entworfen: (f64, f64, f64),
    /// Versatz durch die Dynamik im Augenblick, dB (schon mit der Skalierung)
    versatz_db: f64,
    /// Der Detektor läuft
    dynamik_aktiv: bool,
    /// Die Filter des Bands rechnen nicht (Modus „Lineare Phase“: dort wirkt das Band über den
    /// Filterkern, siehe [`super::phase`]); Glättung und Dynamik laufen weiter
    ohne_filter: bool,
    /// zählt jede Änderung an dem, was das Band tut (Entwurf, Aufbau, an/aus); daran erkennt
    /// der Kernbau der Phasenmodi, dass ein neuer Kern fällig ist
    aenderungen: u32,
    /// `soll_an()` beim letzten Takt
    soll_zuletzt: bool,
}

impl Band {
    pub fn neu(abtastrate: f64) -> Band {
        let takt_rate = abtastrate / TAKT as f64;
        Band {
            benutzt: false,
            an: true,
            typ: EqTyp::Glocke,
            flanke_db: 12,
            steilwand: false,
            stand: EQ_STAND,
            kanal: EqKanal::Stereo,
            frequenz: LogRampe::neu(1000.0, GLEITZEIT_S, takt_rate),
            gain: Rampe::neu(0.0, GLEITZEIT_S, takt_rate),
            q: LogRampe::neu(1.0, GLEITZEIT_S, takt_rate),
            dynamik_db: Rampe::neu(0.0, GLEITZEIT_S, takt_rate),
            dyn_e: DynEinstellung { dynamik_db: 0.0, schwelle_db: -30.0, schwelle_auto: true, attack_ms: 20.0, release_ms: 150.0 },
            dyn_quelle: DynQuelle::Eigen,
            dyn_fremd: false,
            lauf: None,
            mix: Rampe::neu(0.0, BLENDE_S, abtastrate),
            kaskade: Kaskade::neu(),
            satz: Satz::DURCHLASS,
            alt: None,
            kaskade_alt: Kaskade::neu(),
            ueber: Rampe::neu(1.0, UEBERBLENDE_S, abtastrate),
            dynamik: Dynamik::neu(),
            entworfen: (0.0, 0.0, 0.0),
            versatz_db: 0.0,
            dynamik_aktiv: false,
            ohne_filter: false,
            aenderungen: 0,
            soll_zuletzt: false,
        }
    }

    /// Die Filter des Bands rechnen nicht mehr selbst (Modus „Lineare Phase“). Vor dem ersten
    /// Block setzen.
    pub fn ohne_filter(&mut self, an: bool) {
        self.ohne_filter = an;
    }

    /// Zähler aller Änderungen an dem, was das Band tut.
    pub fn aenderungen(&self) -> u32 {
        self.aenderungen
    }

    /// Was das Band gerade tun soll, für den Kernbau der Phasenmodi: das analoge Vorbild mit dem
    /// wirksamen Gain (eingestellter Gain plus Versatz der Dynamik, mal Skalierung), wie es
    /// zuletzt entworfen wurde, und der Kanalweg. `None`, wenn das Band nicht wirkt.
    pub fn bild(&self) -> Option<(Vorgabe, EqKanal)> {
        let a = self.lauf.filter(|_| self.soll_an())?;
        let (f, g, q) = self.entworfen;
        Some((Vorgabe { art: art(a.typ), frequenz: f, gain_db: g, q, ordnung: a.ordnung, steilwand: a.steilwand, alt: a.alt }, a.kanal))
    }

    /// Die digitalen Abschnitte, zu denen das Band gleitet oder auf denen es steht.
    pub fn satz(&self) -> &Satz {
        &self.satz
    }

    /// Das analoge Vorbild mit dem eingestellten Gain mal `skalierung`, ohne Dynamik (für Auto
    /// Gain). `None`, wenn das Band nicht wirken soll.
    pub fn vorgabe_statisch(&self, skalierung: f64) -> Option<Vorgabe> {
        if !self.soll_an() {
            return None;
        }
        Some(self.vorgabe(self.aufbau(), (self.gain.wert() * skalierung).clamp(-90.0, 90.0)))
    }

    pub fn typ(&mut self, typ: EqTyp) {
        self.typ = typ;
    }

    /// Flanke als Stufe des Parameters (Index in `EQ_FLANKEN`).
    pub fn flanke(&mut self, stufe: usize) {
        self.flanke_db = EQ_FLANKEN[stufe.min(EQ_FLANKEN.len() - 1)];
    }

    /// Steilwand (Brickwall) statt der Flanke; wirkt nur bei Hoch- und Tiefpass.
    pub fn steilwand(&mut self, an: bool) {
        self.steilwand = an;
    }

    /// Rechenstand des Bands (0 = wie bis r521).
    pub fn stand(&mut self, stand: u8) {
        self.stand = stand;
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
        let alt = self.stand == EQ_STAND_R521;
        let flanke = eq_wirksame_flanke(self.typ, self.flanke_db, self.stand);
        Aufbau { typ: self.typ, ordnung: ((flanke as usize + 3) / 6).clamp(1, 16), kanal: self.kanal, steilwand: self.steilwand && self.typ.hat_steilwand() && !alt, alt }
    }

    /// Ruht das Band ganz (kein Takt, keine Rechenzeit)?
    #[inline]
    pub fn ruht(&self) -> bool {
        self.lauf.is_none() && !self.soll_an()
    }

    /// Ist das Band dynamisch (mit dem Aufbau, der gerade rechnet)?
    #[inline]
    fn dynamisch(&self) -> bool {
        !self.dyn_fremd && (self.dynamik_db.wert() != 0.0 || self.dynamik_db.ziel_wert() != 0.0) && self.lauf.is_some_and(|a| a.typ.kann_dynamik())
    }

    /// Braucht das Band in diesem Block eine Quelle für seinen Detektor, und welche? (Großzügig:
    /// auch wenn die Dynamik erst in diesem Block anläuft.)
    pub fn braucht_quelle(&self) -> Option<DynQuelle> {
        let dyn_an = !self.dyn_fremd && (self.dynamik_db.wert() != 0.0 || self.dynamik_db.ziel_wert() != 0.0);
        (dyn_an && (self.typ.kann_dynamik() || self.lauf.is_some_and(|a| a.typ.kann_dynamik()))).then_some(self.dyn_quelle)
    }

    /// Versatz durch die Dynamik im Augenblick in dB.
    pub fn versatz_db(&self) -> f64 {
        self.versatz_db
    }

    /// Q2: Pegel am Detektor und wirksame Schwelle der klassischen Dynamik in dBFS (für die
    /// Anzeige); `None`, solange sie nicht läuft.
    pub fn dyn_anzeige(&self) -> Option<(f64, f64)> {
        self.dynamik_aktiv.then(|| (self.dynamik.pegel_db(), if self.dyn_e.schwelle_auto { self.dynamik.auto_schwelle_db().unwrap_or(f64::NEG_INFINITY) } else { self.dyn_e.schwelle_db }))
    }

    /// Zahl der Abschnitte zweiter Ordnung, die gerade rechnen (während eines Umbaus beide
    /// Filter).
    pub fn abschnitte(&self) -> usize {
        self.kaskade.abschnitte() + self.kaskade_alt.abschnitte()
    }

    /// Überblendet das Band gerade von einem alten auf ein neues Filter?
    pub fn ueberblendet(&self) -> bool {
        self.alt.is_some()
    }

    fn vorgabe(&self, a: Aufbau, gain_db: f64) -> Vorgabe {
        Vorgabe { art: art(a.typ), frequenz: self.frequenz.wert(), gain_db, q: self.q.wert(), ordnung: a.ordnung, steilwand: a.steilwand, alt: a.alt }
    }

    /// Wirksamer Gain: (eingestellter Gain + Dynamik) · Skalierung.
    fn gain_wirksam(&self, skalierung: f64, versatz_roh: f64) -> f64 {
        ((self.gain.wert() + versatz_roh) * skalierung).clamp(-90.0, 90.0)
    }

    /// Das alte Filter eines Umbaus wegräumen.
    fn ueberblendung_beenden(&mut self) {
        self.alt = None;
        self.kaskade_alt.setzen(&Satz::DURCHLASS);
        self.ueber.setzen(1.0);
    }

    /// Umbau am laufenden Band: Das bisherige Filter wird zum alten und läuft aus, das neue
    /// beginnt mit dem Ziel-Aufbau, den Zielwerten der Regler und leerem Zustand; die
    /// Überblendung startet (siehe Modulkopf).
    fn umbauen(&mut self, e: &Entwerfer, detektor: &Entwerfer, skalierung: f64, abtastrate: f64) {
        let Some(alt) = self.lauf else { return };
        let neu = self.aufbau();
        std::mem::swap(&mut self.kaskade, &mut self.kaskade_alt);
        self.alt = Some(alt);
        self.lauf = Some(neu);
        self.frequenz.einrasten();
        self.gain.einrasten();
        self.q.einrasten();
        self.dynamik_db.einrasten();
        self.dyn_e.dynamik_db = self.dynamik_db.wert();
        // Dynamik: Detektor und Regelung laufen weiter, der Versatz bleibt stehen
        let mut versatz_roh = 0.0;
        if self.dynamisch() {
            let anders = !self.dynamik_aktiv || Dynamik::detektor_art(alt.typ) != Dynamik::detektor_art(neu.typ) || alt.kanal != neu.kanal;
            if anders && self.dynamik_aktiv {
                self.dynamik.umstimmen();
            }
            self.dynamik.filter_anpassen(detektor, neu.typ, self.frequenz.wert(), self.q.wert(), TAKT as u32, abtastrate / TAKT as f64, anders);
            self.dynamik_aktiv = true;
            versatz_roh = self.dyn_e.dynamik_db * self.dynamik.anteil();
        } else if self.dynamik_aktiv {
            self.dynamik.zuruecksetzen();
            self.dynamik_aktiv = false;
        }
        self.versatz_db = versatz_roh * skalierung;
        let g = self.gain_wirksam(skalierung, versatz_roh);
        e.entwerfen(&self.vorgabe(neu, g), &mut self.satz);
        self.entworfen = (self.frequenz.wert(), g, self.q.wert());
        self.kaskade.setzen(&Satz::DURCHLASS);
        self.kaskade.setzen(&self.satz);
        self.ueber.setzen(0.0);
        self.ueber.ziel(1.0);
        self.aenderungen = self.aenderungen.wrapping_add(1);
    }

    /// Band mit dem Ziel-Aufbau neu aufsetzen (Zustände leer).
    fn aufsetzen(&mut self, e: &Entwerfer, detektor: &Entwerfer, skalierung: f64, abtastrate: f64) {
        let a = self.aufbau();
        self.lauf = Some(a);
        self.ueberblendung_beenden();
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
        self.aenderungen = self.aenderungen.wrapping_add(1);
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
            self.ueberblendung_beenden();
            self.mix.setzen(0.0);
            self.versatz_db = 0.0;
            self.aenderungen = self.aenderungen.wrapping_add(1);
        }
        self.soll_zuletzt = self.soll_an();
    }

    /// Filter- und Detektorzustand löschen, Einstellungen bleiben.
    pub fn zuruecksetzen(&mut self) {
        self.kaskade.zuruecksetzen();
        self.kaskade_alt.zuruecksetzen();
        self.dynamik.zuruecksetzen();
        self.versatz_db = 0.0;
    }

    /// Darf der Stille-Schnellpfad dieses Band überspringen (keine laufende Fahrt/Blende/Umbau/Dynamik)?
    #[inline]
    pub fn stille_bereit(&self, skalierung: f64) -> bool {
        if self.ruht() {
            return true;
        }
        let soll = self.soll_an();
        if soll != self.soll_zuletzt || !soll || self.alt.is_some() {
            return false;
        }
        let Some(a) = self.lauf else {
            return false;
        };
        if a != self.aufbau()
            || self.mix.wert() != 1.0
            || self.mix.laeuft()
            || self.ueber.laeuft()
            || self.frequenz.laeuft()
            || self.gain.laeuft()
            || self.q.laeuft()
            || self.dynamik_db.laeuft()
            || self.kaskade.gleitet()
            || self.kaskade_alt.gleitet()
            || self.dyn_e.dynamik_db != self.dynamik_db.wert()
            || self.versatz_db != 0.0
        {
            return false;
        }
        let (f, q) = (self.frequenz.wert(), self.q.wert());
        let g = self.gain_wirksam(skalierung, 0.0);
        if (f, g, q) != self.entworfen {
            return false;
        }
        if self.dynamisch() {
            self.dynamik_aktiv
                && self.dynamik.still()
                && self.dynamik.entworfen_aktuell(a.typ, f, q)
                && (self.dyn_e.schwelle_auto || super::dynamik::anteil(-300.0, self.dyn_e.schwelle_db, self.dyn_e.dynamik_db) == 0.0)
        } else {
            !self.dynamik_aktiv
        }
    }

    /// Sind alle internen Filter- und Detektorzustände unter `1e-18`?
    #[inline]
    pub fn zustand_still(&self) -> bool {
        self.ruht()
            || (self.kaskade.still()
                && self.kaskade_alt.still()
                && (!self.dynamik_aktiv || self.dynamik.still()))
    }

    /// Leert winzige Filter- und Detektorreste in der Stille (bewahrt gelernte Auto-Schwelle).
    pub fn leise_leeren(&mut self) {
        self.kaskade.zuruecksetzen();
        self.kaskade_alt.zuruecksetzen();
        if self.dynamik_aktiv {
            self.dynamik.leise_leeren();
        }
        self.versatz_db = 0.0;
    }

    /// Im Takt (alle [`TAKT`] Samples): Umbau, Glättung, Dynamik, Koeffizienten.
    pub fn takt(&mut self, e: &Entwerfer, detektor: &Entwerfer, skalierung: f64, abtastrate: f64) {
        let takt_rate = abtastrate / TAKT as f64;
        // --- Umbau ---
        let soll = self.soll_an();
        if soll != self.soll_zuletzt {
            self.soll_zuletzt = soll;
            self.aenderungen = self.aenderungen.wrapping_add(1);
        }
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
                if !soll {
                    self.mix.ziel(0.0);
                    if self.mix.wert() == 0.0 && !self.mix.laeuft() {
                        self.lauf = None;
                        self.kaskade.setzen(&Satz::DURCHLASS);
                        self.ueberblendung_beenden();
                        self.versatz_db = 0.0;
                        self.aenderungen = self.aenderungen.wrapping_add(1);
                        return;
                    }
                } else {
                    self.mix.ziel(1.0);
                }
                // Überblendung fertig: Das alte Filter verschwindet.
                if self.alt.is_some() && self.ueber.wert() == 1.0 && !self.ueber.laeuft() {
                    self.ueberblendung_beenden();
                }
                // Umbau: altes und neues Filter überblenden. Läuft schon eine Überblendung,
                // wartet der nächste Umbau, bis sie fertig ist.
                if soll && self.alt.is_none() && a != self.aufbau() {
                    self.umbauen(e, detektor, skalierung, abtastrate);
                }
            }
        }
        let Some(a) = self.lauf else { return };
        // --- Glättung ---
        // Wartet ein Umbau auf das Ende der laufenden Überblendung, gehören die neuen Werte der
        // Regler schon zum nächsten Filter: Das jetzige behält seine, bis der Umbau beginnt
        // (er übernimmt die Zielwerte dann ohne Gleiten).
        if soll && a != self.aufbau() {
            self.dyn_e.dynamik_db = self.dynamik_db.wert();
        } else {
            self.frequenz.weiter();
            self.q.weiter();
            self.gain.weiter();
            self.dyn_e.dynamik_db = self.dynamik_db.weiter();
        }
        let (f, q) = (self.frequenz.wert(), self.q.wert());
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
            self.aenderungen = self.aenderungen.wrapping_add(1);
            if !self.ohne_filter {
                e.entwerfen(&self.vorgabe(a, g), &mut self.satz);
                self.kaskade.ziel(&self.satz, TAKT as u32);
            }
        }
    }

    /// Ein Stück (höchstens [`TAKT`] Samples) ohne die Filter: Der Detektor der Dynamik hört
    /// zu, die Blenden laufen weiter (Modus „Lineare Phase“).
    pub fn leerlauf(&mut self, s: &Stueck) {
        let Some(a) = self.lauf else { return };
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
        for _ in 0..s.l.len() {
            self.mix.weiter();
            self.ueber.weiter();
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
        if let Some(alt) = self.alt {
            // Umbau: beide Filter rechnen denselben Eingang, überblendet wird ihre Wirkung
            let (mut al, mut ar, mut nl, mut nr) = ([0.0; TAKT], [0.0; TAKT], [0.0; TAKT], [0.0; TAKT]);
            aenderung(&mut self.kaskade_alt, alt.kanal, s.l, s.r, &mut al, &mut ar);
            aenderung(&mut self.kaskade, a.kanal, s.l, s.r, &mut nl, &mut nr);
            for i in 0..n {
                let w = gewicht(self.ueber.weiter());
                let m = if voll { 1.0 } else { self.mix.weiter() };
                s.l[i] += (al[i] + (nl[i] - al[i]) * w) * m;
                s.r[i] += (ar[i] + (nr[i] - ar[i]) * w) * m;
            }
            return;
        }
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
    fn gewicht_der_ueberblendung_ist_weich_und_summiert_auf_eins() {
        assert_eq!((gewicht(0.0), gewicht(0.5), gewicht(1.0)), (0.0, 0.5, 1.0));
        let mut vor = 0.0;
        for i in 1..=1000 {
            let u = i as f64 / 1000.0;
            let w = gewicht(u);
            // steigt stetig, nie steiler als 1,5 (Mitte); altes und neues Gewicht ergeben 1
            assert!(w > vor && w - vor < 1.5001 / 1000.0, "{u}: {vor} → {w}");
            assert!((gewicht(1.0 - u) - (1.0 - w)).abs() < 1e-12);
            vor = w;
        }
        // weicher Anfang: nach einem Zehntel der Zeit erst 2,8 % (linear wären es 10 %)
        assert!((gewicht(0.1) - 0.028).abs() < 1e-12);
    }

    #[test]
    fn umbau_rechnet_mit_zwei_filtern_nur_waehrend_der_ueberblendung() {
        let fs = 48_000.0;
        let (e, d) = (Entwerfer::neu(fs), Entwerfer::ohne_korrektur(fs));
        let mut b = Band::neu(fs);
        b.benutzt = true;
        b.typ(EqTyp::Hochpass);
        b.flanke(3); // 24 dB/Okt: zwei Abschnitte
        b.frequenz(100.0);
        b.einrasten(&e, &d, 1.0, fs);
        assert!(!b.ueberblendet());
        let ruhe = b.abschnitte();
        assert_eq!(ruhe, 2);
        let takte = |b: &mut Band, n: usize| {
            for _ in 0..n {
                b.takt(&e, &d, 1.0, fs);
                let (mut l, mut r) = ([0.1; TAKT], [0.1; TAKT]);
                b.rechnen(&mut Stueck { l: &mut l, r: &mut r, eigen: None, sidechain: None });
            }
        };
        takte(&mut b, 4);
        b.flanke(5); // 48 dB/Okt: vier Abschnitte
        takte(&mut b, 1);
        assert!(b.ueberblendet(), "der Umbau beginnt im nächsten Takt");
        assert_eq!(b.abschnitte(), 2 + 4, "altes und neues Filter rechnen nebeneinander");
        // 10 ms = 30 Takte bei 48 kHz: danach ist das alte Filter weg
        takte(&mut b, 29);
        assert!(b.ueberblendet());
        takte(&mut b, 1);
        assert!(!b.ueberblendet(), "nach 10 ms ist die Überblendung fertig");
        assert_eq!(b.abschnitte(), 4);
        // zweiter Umbau während der Überblendung: wartet, nie mehr als zwei Filter
        b.flanke(7); // 96 dB/Okt: acht Abschnitte
        takte(&mut b, 5);
        b.flanke(1); // 12 dB/Okt, noch während 48 → 96 überblendet
        takte(&mut b, 5);
        assert_eq!(b.abschnitte(), 4 + 8);
        takte(&mut b, 21);
        assert!(b.ueberblendet(), "der wartende Umbau beginnt, sobald der erste fertig ist");
        assert_eq!(b.abschnitte(), 8 + 1);
        takte(&mut b, 30);
        assert!(!b.ueberblendet());
        assert_eq!(b.abschnitte(), 1);
    }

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
