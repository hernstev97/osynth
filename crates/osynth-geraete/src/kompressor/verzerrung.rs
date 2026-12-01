//! Verzerrung hinter Make-up: ein Clipper mit der Decke 0 dBFS in den Stufen Weich, Hart, Clip.
//!
//! Vorbild (Messung Dritter, H. Lagerfeldt): „Soft“ hat ein Knie und gibt 3 dB mehr Pegel in
//! den Clipper, „Hard“ ein kleines Knie und 1,5 dB, „Clip“ schneidet ohne Zusatzpegel ab.
//! Die Breite der Knie ist eine **Annahme**.
//!
//! ## Sauberkeit
//! Ein Clipper erzeugt Obertöne weit über der halben Abtastrate. Darum rechnet die Stufe bei
//! **8-facher Abtastrate mit ADAA** (`bausteine::saettigung`): Für einen Sinus 12 dB über der
//! Decke liegt das Aliasing im hörbaren Band damit etwa 90 bis 110 dB unter der Grundwelle
//! statt 45 bis 70 dB bei naivem Abschneiden.
//!
//! ## Keine gemeldete Latenz, phasenstarrer Mix
//! Die Überabtastung nutzt die IIR-Halbbänder ohne Latenz. Solange die Verzerrung an ist,
//! läuft das Signal durch diese Filter: Betrag flach bis 20 kHz, aber eine frequenzabhängige
//! Laufzeit (etwa 4,5 Samples bei tiefen Frequenzen, mehr an der Bandkante). Damit der
//! Mix-Regler keinen Kammfilter erzeugt, läuft der trockene Weg durch **genau dieselbe
//! lineare Kette** ([`Zwilling`]). Beim Ein- und Ausschalten wird 10 ms übergeblendet.
//!
//! ## Grenze: die Decke
//! Die Decke gilt bei der hohen Rate. Das bandbegrenzte Abbild eines abgeschnittenen Signals
//! schwingt an den Kanten über; nach dem Heruntertasten liegen einzelne Samples deshalb über
//! 0 dBFS (gemessen bei stark übersteuertem Material: bis etwa +2,3 dB bei „Clip“ und +3,2 dB
//! bei „Weich“). Das ist der Preis für das fehlende Aliasing ([`DECKE_FEST`]). Wer eine feste
//! Decke braucht, schaltet den Limiter dahinter ein.
use super::naht::{Gleiter, PegelGleiter};
use crate::bausteine::saettigung::{Adaa1, AdaaAusgleich, KnieClip, ZweiPunktMittel};
use crate::bausteine::ueberabtastung::{Hoch8, Runter8};
use osynth_modell::Verzerrung;

/// Zusatzpegel in den Clipper und halbe Kniebreite (linear, bezogen auf die Decke 1) je Stufe.
pub fn stufe(v: Verzerrung) -> (f64, f64) {
    match v {
        Verzerrung::Aus => (0.0, 0.0),
        // +3 dB (M); Knie von −6 dB bis +3,5 dB (A)
        Verzerrung::Weich => (3.0, 0.5),
        // +1,5 dB (M); kleines Knie von −1,4 dB bis +1,2 dB (A)
        Verzerrung::Hart => (1.5, 0.15),
        // schlichtes Abschneiden (M)
        Verzerrung::Clip => (0.0, 0.0),
    }
}

/// Nach dem Heruntertasten noch einmal hart bei ±1 begrenzen? **Aus**, weil gemessen: Das
/// macht die Decke zwar fest, bringt aber fast das ganze Aliasing des naiven Abschneidens
/// zurück (Fremdanteile bei einem Sinus 12 dB über der Decke: −20 bis −50 dB statt −94 bis
/// −136 dB). Für eine feste Decke ist der Limiter da.
pub const DECKE_FEST: bool = false;

#[derive(Clone, Copy, Debug)]
struct Kanal {
    hoch: Hoch8,
    runter: Runter8,
    adaa: Adaa1,
    ausgleich: AdaaAusgleich,
}

/// Der trockene Weg durch dieselbe lineare Kette wie der bearbeitete.
#[derive(Clone, Copy, Debug)]
struct Zwilling {
    hoch: Hoch8,
    runter: Runter8,
    mittel: ZweiPunktMittel,
    ausgleich: AdaaAusgleich,
}

/// Die Verzerrungsstufe für zwei Kanäle samt trockenem Zwilling.
#[derive(Clone, Copy, Debug)]
pub struct Verzerrer {
    nass: [Kanal; 2],
    trocken: [Zwilling; 2],
    vor: PegelGleiter,
    knie: Gleiter,
    /// 0 = aus (Signal läuft unberührt vorbei), 1 = an
    blende: Gleiter,
    /// der Zwilling lief im letzten Sample mit
    zwilling_warm: bool,
}

impl Verzerrer {
    pub fn neu(abtastrate: f64) -> Verzerrer {
        let k = Kanal { hoch: Hoch8::neu(), runter: Runter8::neu(), adaa: Adaa1::default(), ausgleich: AdaaAusgleich::default() };
        let z = Zwilling { hoch: Hoch8::neu(), runter: Runter8::neu(), mittel: ZweiPunktMittel::default(), ausgleich: AdaaAusgleich::default() };
        Verzerrer {
            nass: [k; 2],
            trocken: [z; 2],
            vor: PegelGleiter::neu(0.02, abtastrate, 0.0),
            knie: Gleiter::neu(0.02, abtastrate, 0.0),
            blende: Gleiter::neu(0.01, abtastrate, 0.0),
            zwilling_warm: false,
        }
    }

    pub fn einstellen(&mut self, v: Verzerrung) {
        if v == Verzerrung::Aus {
            // Pegel und Knie bleiben stehen, bis ausgeblendet ist
            self.blende.ziel(0.0);
            return;
        }
        let (vor_db, knie) = stufe(v);
        self.vor.ziel(vor_db);
        self.knie.ziel(knie);
        if self.blende.wert() == 0.0 && !self.blende.gleitet() {
            // aus dem Stand: sofort mit den richtigen Werten beginnen
            self.vor.einrasten();
            self.knie.einrasten();
        }
        self.blende.ziel(1.0);
    }

    pub fn einrasten(&mut self) {
        self.vor.einrasten();
        self.knie.einrasten();
        self.blende.einrasten();
    }

    /// Muss die Stufe gerechnet werden?
    #[inline(always)]
    pub fn aktiv(&self) -> bool {
        self.blende.wert() > 0.0 || self.blende.gleitet()
    }

    /// Ein Stereo-Sample: `nass` hinter Make-up, `trocken` der trockene Weg des Mix.
    /// `trocken_noetig`: Der Mix steht unter 100 % (sonst spart die Stufe den Zwilling).
    #[inline]
    pub fn schritt(&mut self, nass: [f64; 2], trocken: [f64; 2], trocken_noetig: bool) -> ([f64; 2], [f64; 2]) {
        let b = self.blende.naechster();
        let vor = self.vor.naechster();
        let k = KnieClip { knie: self.knie.naechster() };
        let mut aus = nass;
        for (ch, kanal) in self.nass.iter_mut().enumerate() {
            let u = kanal.hoch.schritt(nass[ch] * vor);
            let y = kanal.runter.schritt(u.map(|v| kanal.ausgleich.schritt(kanal.adaa.schritt(&k, v))));
            let y = if DECKE_FEST { y.clamp(-1.0, 1.0) } else { y };
            aus[ch] = nass[ch] + b * (y - nass[ch]);
        }
        let mut tr = trocken;
        if trocken_noetig {
            for (ch, z) in self.trocken.iter_mut().enumerate() {
                let u = z.hoch.schritt(trocken[ch]);
                let y = z.runter.schritt(u.map(|v| z.ausgleich.schritt(z.mittel.schritt(v))));
                tr[ch] = trocken[ch] + b * (y - trocken[ch]);
            }
            self.zwilling_warm = true;
        } else if self.zwilling_warm {
            self.zwilling_warm = false;
            for z in &mut self.trocken {
                z.hoch.zuruecksetzen();
                z.runter.zuruecksetzen();
                z.mittel.zuruecksetzen();
                z.ausgleich.zuruecksetzen();
            }
        }
        if b == 0.0 && !self.blende.gleitet() {
            // ausgeblendet: Zustand löschen, damit das nächste Einschalten sauber beginnt
            self.zuruecksetzen();
        }
        (aus, tr)
    }

    pub fn zuruecksetzen(&mut self) {
        for k in &mut self.nass {
            k.hoch.zuruecksetzen();
            k.runter.zuruecksetzen();
            k.adaa.zuruecksetzen();
            k.ausgleich.zuruecksetzen();
        }
        for z in &mut self.trocken {
            z.hoch.zuruecksetzen();
            z.runter.zuruecksetzen();
            z.mittel.zuruecksetzen();
            z.ausgleich.zuruecksetzen();
        }
        self.zwilling_warm = false;
    }

    pub fn beruhigen(&mut self) {
        for k in &mut self.nass {
            k.hoch.beruhigen();
            k.runter.beruhigen();
            k.ausgleich.beruhigen();
        }
        for z in &mut self.trocken {
            z.hoch.beruhigen();
            z.runter.beruhigen();
            z.ausgleich.beruhigen();
        }
    }
}
