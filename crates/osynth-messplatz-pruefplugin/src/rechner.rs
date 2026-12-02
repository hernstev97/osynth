//! Der Rechenkern des Prüf-Plugins, ohne CLAP: Parameterwerte, daraus das Prüfgerät, Blöcke.
//! Alles hier läuft im Audio-Thread und reserviert nach [`Rechner::neu`] keinen Speicher.
use crate::parameter::{ANZAHL, MAX_SAMPLES, Werte, begrenzen, referenz_aus_werten};
use osynth_messplatz::referenz::{Geraet, Referenz, ReferenzFehler};

/// Parameterwerte und das Gerät, das sie ergeben.
///
/// * Ein Parameter wirkt sofort, ohne Glättung: [`Rechner::wert_setzen`] merkt den Wert vor,
///   [`Rechner::uebernehmen`] stellt das Gerät um. Ändert sich dabei die Beschreibung des Geräts
///   (ein Feld, das das Gerät hat, oder die Geräteart), beginnt es mit leerem Zustand. Ein
///   Parameter, den das eingestellte Gerät nicht hat, ändert nichts.
/// * Ergeben die Werte kein gültiges Gerät (f0 ab der halben Abtastrate, q = 0, Ordnung 3,
///   Periode nicht durch 4 teilbar …), ist der Ausgang **still**, bis sie wieder gültig sind.
///   Ein Prüfgerät, das stattdessen etwas Ähnliches rechnet, würde eine Messung verfälschen.
pub struct Rechner {
    abtastrate: u32,
    werte: Werte,
    geraet: Geraet,
    fehler: Option<ReferenzFehler>,
    vorgemerkt: bool,
}

impl Rechner {
    /// Legt den Rechner an und hält Speicher für die längste Verzögerung vor ([`MAX_SAMPLES`]).
    pub fn neu(abtastrate: u32, werte: Werte) -> Rechner {
        let mut r = Rechner { abtastrate, werte: [0.0; ANZAHL], geraet: Geraet::mit_vorrat(MAX_SAMPLES as usize), fehler: None, vorgemerkt: false };
        r.alle_setzen(&werte);
        r
    }

    /// Einen Parameter vormerken (natürlicher Wert; wird begrenzt und bei gestuften Parametern
    /// gerundet). Gibt den übernommenen Wert zurück, `None` für unbekannte IDs und NaN.
    pub fn wert_setzen(&mut self, id: u32, wert: f64) -> Option<f64> {
        let w = begrenzen(id, wert)?;
        let platz = &mut self.werte[id as usize - 1];
        if platz.to_bits() != w.to_bits() {
            *platz = w;
            self.vorgemerkt = true;
        }
        Some(w)
    }

    /// Vorgemerkte Parameter wirksam machen. Stellt das Gerät nur um, wenn sich seine
    /// Beschreibung geändert hat. `true`, wenn umgestellt wurde.
    pub fn uebernehmen(&mut self) -> bool {
        if !self.vorgemerkt {
            return false;
        }
        self.vorgemerkt = false;
        let neu = referenz_aus_werten(&self.werte);
        if self.fehler.is_none() && neu == *self.geraet.referenz() {
            return false;
        }
        self.einstellen(&neu);
        true
    }

    /// Alle Werte auf einmal setzen (Zustand laden): Das Gerät beginnt immer mit leerem Zustand.
    pub fn alle_setzen(&mut self, werte: &Werte) {
        for (i, w) in werte.iter().enumerate() {
            if let Some(w) = begrenzen(i as u32 + 1, *w) {
                self.werte[i] = w;
            }
        }
        self.vorgemerkt = false;
        let neu = referenz_aus_werten(&self.werte);
        self.einstellen(&neu);
    }

    fn einstellen(&mut self, neu: &Referenz) {
        self.fehler = self.geraet.einstellen(neu, self.abtastrate).err();
    }

    /// Zustand des Geräts leeren (CLAP `reset`), Einstellung behalten.
    pub fn zuruecksetzen(&mut self) {
        self.geraet.zuruecksetzen();
    }

    /// Einen Block an Ort und Stelle rechnen. Bei ungültiger Einstellung ist der Ausgang still.
    pub fn rechnen(&mut self, links: &mut [f32], rechts: &mut [f32]) {
        self.kanal(0, links);
        self.kanal(1, rechts);
    }

    /// Einen Block eines Kanals rechnen (0 = links, 1 = rechts).
    pub fn kanal(&mut self, kanal: usize, puffer: &mut [f32]) {
        self.kanal_mit(kanal, puffer, None);
    }

    /// Wie [`Rechner::kanal`], dazu derselbe Kanal des Neben-Eingangs (Sidechain).
    pub fn kanal_mit(&mut self, kanal: usize, puffer: &mut [f32], neben: Option<&[f32]>) {
        if self.fehler.is_some() {
            puffer.fill(0.0);
        } else {
            self.geraet.kanal_mit(kanal, puffer, neben);
        }
    }

    /// Die Werte aller Parameter, wie sie gerade gelten (vorgemerkte eingeschlossen).
    pub fn werte(&self) -> &Werte {
        &self.werte
    }

    /// Das Gerät, das gerade rechnet (bei ungültiger Einstellung das letzte gültige).
    pub fn referenz(&self) -> &Referenz {
        self.geraet.referenz()
    }

    /// Warum die Einstellung ungültig ist, falls sie es ist.
    pub fn fehler(&self) -> Option<ReferenzFehler> {
        self.fehler
    }

    /// Latenz der Einstellung in Samples (Verzögerung: N, sonst 0).
    pub fn latenz(&self) -> u32 {
        referenz_aus_werten(&self.werte).latenz()
    }

    pub fn abtastrate(&self) -> u32 {
        self.abtastrate
    }
}
