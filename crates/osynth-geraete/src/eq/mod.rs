//! Kanal-EQ (OSY-29): bis zu 24 Bänder, jede Kurve entspricht bis kurz vor die halbe
//! Abtastrate ihrem analogen Vorbild ([`soll`]), dynamische Bänder hören auf das eigene Signal
//! oder die externe Sidechain.
//!
//! # Aufbau
//! * [`soll`]: die Soll-Kurven (Vertrag für DSP und Oberfläche).
//! * [`band`]: ein Band mit Glättung seiner Einstellungen, Filterkaskade
//!   ([`crate::bausteine::filter`]), der Blende beim Ein- und Ausschalten und der Überblendung
//!   beim Umbau.
//! * [`dynamik`]: Detektor, Kennlinie und Zeiten der dynamischen Bänder.
//! * dieses Modul: das Gerät [`KanalEq`] (Parameter, Takt, Kanalwege, Ausgang).
//!
//! # Signalweg
//! Der Block wird in `f64` gewandelt, läuft durch die Bänder in der Reihenfolge ihrer Plätze,
//! bekommt den Ausgangspegel und wird zurück nach `f32` gewandelt. Ein Band wirkt auf beide
//! Kanäle, nur links, nur rechts, auf die Mitte oder die Seite ([`osynth_modell::EqKanal`]).
//! Wirkt kein Band und steht der Ausgang auf 0 dB, bleibt der Block Bit für Bit, wie er war.
//!
//! # Takt
//! Alle [`TAKT`] Samples (unabhängig von der Blockgröße der Engine) schreiten die Glätter der
//! Einstellungen fort, bestimmen die dynamischen Bänder ihren Versatz, und Bänder, an denen
//! sich etwas geändert hat, entwerfen ihre Koeffizienten neu. Dazwischen gleiten die
//! Koeffizienten linear von Sample zu Sample. Ruhende Einstellungen kosten nichts.
//!
//! # Umbau ohne Knacken und ohne Lücke
//! Band an oder aus, Band anlegen oder löschen: Das Band blendet in [`BLENDE_S`] ein bzw. aus.
//! Wechsel von Art, Flanke oder Kanal: Altes und neues Filter rechnen [`UEBERBLENDE_S`] lang
//! nebeneinander und werden überblendet, das Band wirkt durchgehend (ge-17, siehe [`band`]).
//! Frequenz, Gain, Q, Dynamik, Skalierung und Ausgang gleiten in [`GLEITZEIT_S`].
//!
//! # Rechenmodus
//! Heute gibt es nur [`Rechenmodus::MinimalPhase`] (Latenz 0). Ein weiterer Modus (lineare
//! Phase, OSY-59) bekommt einen eigenen Zweig in [`Geraet::prozess`] und [`Geraet::latenz`]; die
//! Einstellungen der Bänder und ihre Glättung in [`band::Band`] bleiben dieselben, die
//! Soll-Kurve dafür liefert [`soll::gesamt_antwort`].
use crate::bausteine::filter::Entwerfer;
use crate::bausteine::glaettung::{Rampe, db_zu_faktor};
use crate::{Anzeige, Geraet};
use band::{Band, Stueck};
use osynth_modell::{DynQuelle, EQ_BAENDER, EqKanal, EqTyp, eq_param};

pub mod angleich;
pub mod band;
pub mod bandregler;
pub mod dynamik;
pub mod soll;
pub mod spektral;

/// Abstand in Samples, in dem Einstellungen fortschreiten und Koeffizienten neu entstehen
pub const TAKT: usize = 16;
/// Zeit, in der Frequenz, Gain, Q, Dynamik, Skalierung und Ausgang zu einem neuen Wert gleiten
pub const GLEITZEIT_S: f64 = 0.020;
/// Dauer der Aus- bzw. Einblende eines Bands (an/aus, anlegen/löschen)
pub const BLENDE_S: f64 = 0.005;
/// Dauer der Überblendung vom alten auf das neue Filter, wenn Art, Flanke oder Kanal eines
/// Bands wechseln (ge-17)
pub const UEBERBLENDE_S: f64 = 0.010;

/// Wie der EQ rechnet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Rechenmodus {
    /// Minimalphasig wie das analoge Vorbild, ohne Latenz
    #[default]
    MinimalPhase,
}

pub struct KanalEq {
    abtastrate: f64,
    modus: Rechenmodus,
    entwerfer: Entwerfer,
    /// für die Detektorfilter der dynamischen Bänder (ohne Korrekturabschnitt)
    detektor: Entwerfer,
    baender: Box<[Band]>,
    /// Q2: Dynamik je Band im Modus „Band“ (rechnet hinter dem Band dazu)
    regler: Box<[bandregler::Bandregler]>,
    /// Q2: spektrale Dynamik aller Bänder im Modus „Spektral“ (eine Stufe hinter den Bändern)
    spektral: spektral::Stufe,
    skalierung: Rampe,
    ausgang_db: Rampe,
    /// Ausgangsfaktor im Augenblick, gleitet je Sample
    ausgang: f64,
    ausgang_ziel: f64,
    ausgang_delta: f64,
    ausgang_rest: u32,
    /// Samples bis zum nächsten Takt
    takt_rest: usize,
    l: Box<[f64]>,
    r: Box<[f64]>,
    /// Eingang vor den Bändern (Quelle der Detektoren)
    eigen: [Box<[f64]>; 2],
    sidechain: [Box<[f64]>; 2],
}

impl KanalEq {
    pub fn neu(abtastrate: f64, max_block: usize) -> KanalEq {
        let takt_rate = abtastrate / TAKT as f64;
        let puffer = || vec![0.0f64; max_block].into_boxed_slice();
        KanalEq {
            abtastrate,
            modus: Rechenmodus::MinimalPhase,
            entwerfer: Entwerfer::neu(abtastrate),
            detektor: Entwerfer::ohne_korrektur(abtastrate),
            baender: (0..EQ_BAENDER).map(|_| Band::neu(abtastrate)).collect(),
            regler: (0..EQ_BAENDER).map(|_| bandregler::Bandregler::neu(abtastrate)).collect(),
            spektral: spektral::Stufe::neu(abtastrate),
            skalierung: Rampe::neu(1.0, GLEITZEIT_S, takt_rate),
            ausgang_db: Rampe::neu(0.0, GLEITZEIT_S, takt_rate),
            ausgang: 1.0,
            ausgang_ziel: 1.0,
            ausgang_delta: 0.0,
            ausgang_rest: 0,
            takt_rest: 0,
            l: puffer(),
            r: puffer(),
            eigen: [puffer(), puffer()],
            sidechain: [puffer(), puffer()],
        }
    }

    pub fn modus(&self) -> Rechenmodus {
        self.modus
    }

    /// Zahl der Filterabschnitte zweiter Ordnung, die gerade rechnen (über alle Bänder).
    pub fn abschnitte(&self) -> usize {
        self.baender.iter().map(|b| b.abschnitte()).sum()
    }

    /// Tut der EQ gerade gar nichts (kein Band wirkt, Ausgang 0 dB)?
    fn ruht(&self) -> bool {
        self.ausgang == 1.0
            && self.ausgang_rest == 0
            && !self.ausgang_db.laeuft()
            && self.ausgang_db.wert() == 0.0
            && self.baender.iter().all(|b| b.ruht())
            && self.regler.iter().all(|z| z.ruht())
            && self.spektral.ruht()
    }

    fn takt(&mut self, anzeige: &Anzeige) {
        let skalierung = self.skalierung.weiter();
        let ziel = db_zu_faktor(self.ausgang_db.weiter());
        if ziel != self.ausgang_ziel || self.ausgang != ziel {
            self.ausgang_ziel = ziel;
            self.ausgang_delta = (ziel - self.ausgang) / TAKT as f64;
            self.ausgang_rest = TAKT as u32;
        }
        for (platz, ((b, z), az)) in self.baender.iter_mut().zip(self.regler.iter_mut()).zip(&anzeige.band_dyn_db).enumerate() {
            let spektral = self.spektral.versatz_db(platz);
            if b.ruht() && z.ruht() && spektral == 0.0 {
                continue;
            }
            if !b.ruht() {
                b.takt(&self.entwerfer, &self.detektor, skalierung, self.abtastrate);
            }
            z.takt(&self.entwerfer, skalierung);
            az.setzen((b.versatz_db() + z.versatz_db() + spektral) as f32);
        }
        self.spektral.takt(skalierung);
    }

    fn rechne_minimalphasig(&mut self, l: &mut [f32], r: &mut [f32], sidechain: Option<[&[f32]; 2]>, anzeige: &Anzeige) {
        let _denormal = crate::bausteine::denormal::Schutz::an();
        let n = l.len().min(r.len()).min(self.l.len());
        if self.ruht() {
            for x in &mut l[..n] {
                if !x.is_finite() {
                    *x = 0.0;
                }
            }
            for x in &mut r[..n] {
                if !x.is_finite() {
                    *x = 0.0;
                }
            }
            return;
        }
        for i in 0..n {
            self.l[i] = if l[i].is_finite() { l[i] as f64 } else { 0.0 };
            self.r[i] = if r[i].is_finite() { r[i] as f64 } else { 0.0 };
        }
        // Quellen der Detektoren
        let (mut mit_eigen, mut mit_sidechain) = (false, false);
        for quelle in self.baender.iter().map(|b| b.braucht_quelle()).chain(self.regler.iter().map(|z| z.braucht_quelle())).chain(self.spektral.braucht_quellen()) {
            match quelle {
                Some(DynQuelle::Sidechain) if sidechain.is_some() => mit_sidechain = true,
                Some(_) => mit_eigen = true,
                None => {}
            }
        }
        if mit_eigen {
            self.eigen[0][..n].copy_from_slice(&self.l[..n]);
            self.eigen[1][..n].copy_from_slice(&self.r[..n]);
        }
        if let (true, Some([a, b])) = (mit_sidechain, sidechain) {
            for i in 0..n.min(a.len()).min(b.len()) {
                self.sidechain[0][i] = if a[i].is_finite() { a[i] as f64 } else { 0.0 };
                self.sidechain[1][i] = if b[i].is_finite() { b[i] as f64 } else { 0.0 };
            }
        }
        let mut pos = 0;
        while pos < n {
            if self.takt_rest == 0 {
                self.takt(anzeige);
                self.takt_rest = TAKT;
            }
            let len = self.takt_rest.min(n - pos);
            let bis = pos + len;
            let (pl, pr) = (&mut self.l[pos..bis], &mut self.r[pos..bis]);
            let eigen = mit_eigen.then(|| (&self.eigen[0][pos..bis], &self.eigen[1][pos..bis]));
            let sc = mit_sidechain.then(|| (&self.sidechain[0][pos..bis], &self.sidechain[1][pos..bis]));
            for (b, z) in self.baender.iter_mut().zip(self.regler.iter_mut()) {
                if b.ruht() && z.ruht() {
                    continue;
                }
                z.merken(pl, pr);
                b.rechnen(&mut Stueck { l: pl, r: pr, eigen, sidechain: sc });
                z.rechnen(pl, pr, eigen, sc);
            }
            self.spektral.rechnen(pl, pr, eigen, sc);
            // Ausgangspegel
            if self.ausgang_rest > 0 {
                let m = (self.ausgang_rest as usize).min(len);
                for i in 0..m {
                    self.ausgang += self.ausgang_delta;
                    pl[i] *= self.ausgang;
                    pr[i] *= self.ausgang;
                }
                self.ausgang_rest -= m as u32;
                if self.ausgang_rest == 0 {
                    self.ausgang = self.ausgang_ziel;
                }
                for i in m..len {
                    pl[i] *= self.ausgang;
                    pr[i] *= self.ausgang;
                }
            } else if self.ausgang != 1.0 {
                for i in 0..len {
                    pl[i] *= self.ausgang;
                    pr[i] *= self.ausgang;
                }
            }
            self.takt_rest -= len;
            pos = bis;
        }
        let mut sauber = true;
        for i in 0..n {
            let vl = self.l[i] as f32;
            let vr = self.r[i] as f32;
            if !(vl.is_finite() && vr.is_finite()) {
                sauber = false;
            }
            l[i] = vl;
            r[i] = vr;
        }
        if !sauber {
            self.zuruecksetzen();
            l[..n].fill(0.0);
            r[..n].fill(0.0);
        }
    }
}

impl Geraet for KanalEq {
    fn parameter(&mut self, id: u32, wert: f64) {
        use eq_param::*;
        if !wert.is_finite() {
            return;
        }
        if let Some((platz, k)) = zerlegen_ext(id) {
            // Q2: zweiter Block (Dynamik-Modus, Zeiten in Prozent, Auslöser, Spektral)
            if let (Some(b), Some(z)) = (self.baender.get_mut(platz as usize), self.regler.get_mut(platz as usize)) {
                if k == DYN_MODUS {
                    b.dyn_fremd = wert >= 0.5;
                }
                z.parameter_ext(k, wert);
                self.spektral.parameter_ext(platz as usize, k, wert);
            }
            return;
        }
        let Some((platz, k)) = zerlegen(id) else {
            match id {
                AUSGANG => self.ausgang_db.ziel(wert),
                SKALIERUNG => self.skalierung.ziel(wert),
                SPEKTRAL_AUFLOESUNG => self.spektral.aufloesung(wert),
                _ => {}
            }
            return;
        };
        if let Some(z) = self.regler.get_mut(platz as usize) {
            z.parameter(k, wert);
            self.spektral.parameter(platz as usize, k, wert);
        }
        let Some(b) = self.baender.get_mut(platz as usize) else { return };
        let an = wert >= 0.5;
        let stufe = wert.round().max(0.0) as usize;
        match k {
            BENUTZT => b.benutzt = an,
            AN => b.an = an,
            TYP => b.typ(EqTyp::aus_index(stufe)),
            FREQUENZ => b.frequenz(wert),
            GAIN => b.gain(wert),
            Q => b.q(wert),
            FLANKE => b.flanke(stufe),
            KANAL => b.kanal(EqKanal::ALLE[stufe.min(EqKanal::ALLE.len() - 1)]),
            DYNAMIK => b.dynamik(wert),
            SCHWELLE => b.dyn_e.schwelle_db = wert,
            SCHWELLE_AUTO => b.dyn_e.schwelle_auto = an,
            ATTACK => b.dyn_e.attack_ms = wert,
            RELEASE => b.dyn_e.release_ms = wert,
            DYN_QUELLE => b.dyn_quelle = if an { DynQuelle::Sidechain } else { DynQuelle::Eigen },
            _ => {}
        }
    }

    fn einrasten(&mut self) {
        self.skalierung.einrasten();
        self.ausgang_db.einrasten();
        self.ausgang = db_zu_faktor(self.ausgang_db.wert());
        self.ausgang_ziel = self.ausgang;
        self.ausgang_rest = 0;
        self.takt_rest = 0;
        let s = self.skalierung.wert();
        for b in self.baender.iter_mut() {
            b.einrasten(&self.entwerfer, &self.detektor, s, self.abtastrate);
        }
        for z in self.regler.iter_mut() {
            z.einrasten(&self.entwerfer, s);
        }
        self.spektral.einrasten(s, self.l.len());
    }

    fn prozess(&mut self, l: &mut [f32], r: &mut [f32], sidechain: Option<[&[f32]; 2]>, anzeige: &Anzeige) {
        match self.modus {
            Rechenmodus::MinimalPhase => self.rechne_minimalphasig(l, r, sidechain, anzeige),
        }
    }

    fn zuruecksetzen(&mut self) {
        for b in self.baender.iter_mut() {
            b.zuruecksetzen();
        }
        for z in self.regler.iter_mut() {
            z.zuruecksetzen();
        }
        self.spektral.zuruecksetzen();
    }

    fn latenz(&self) -> usize {
        match self.modus {
            Rechenmodus::MinimalPhase => self.spektral.latenz(),
        }
    }
}
