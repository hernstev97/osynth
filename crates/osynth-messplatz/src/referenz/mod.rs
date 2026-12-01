//! Prüfgeräte mit bekannter Antwort, gerechnet im Zeitbereich (64 Bit, Ausgang 32 Bit).
//! Die Rechenvorschrift je Gerät steht in `docs/messplatz-verfahren.md`, Abschnitt „Prüfgeräte“.
//! Die Sollwerte dazu rechnet [`crate::soll`] auf einem anderen Weg (aus den Formeln).
//!
//! * [`Referenz`]: Beschreibung eines Prüfgeräts (steht so in `fall.json` und im Zustand des
//!   Prüf-Plugins `osynth-messplatz-pruefplugin`)
//! * [`Geraet`]: das Gerät selbst, für eine Abtastrate angelegt; rechnet Blöcke ohne Reservierung
//! * [`ReferenzKandidat`]: das Gerät als [`Kandidat`] im selben Programm
//! * [`filter`]: Koeffizienten der Filter (Cookbook, Butterworth)
use crate::aufnahme::{KandidatInfo, Stereo};
use crate::kandidat::{Kandidat, Parameter};
use serde::{Deserialize, Serialize};
use std::fmt;

pub mod filter;
mod geraet;

pub use geraet::Geraet;

/// Längste Verzögerung in Samples, die ein Prüfgerät annimmt.
pub const MAX_VERZOEGERUNG: u32 = 1 << 24;
/// Längste Periode der Prüffrequenz des Kompressors in Samples.
pub const MAX_PERIODE: u32 = 1 << 24;

/// Beschreibung eines Prüfgeräts. Steht als `soll` in `fall.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "geraet", rename_all = "snake_case")]
pub enum Referenz {
    Durch,
    Verzoegerung { samples: u32 },
    Glocke { f0: f64, q: f64, gain_db: f64 },
    TiefenShelf { f0: f64, q: f64, gain_db: f64 },
    HoehenShelf { f0: f64, q: f64, gain_db: f64 },
    /// `ordnung`: 1, 2, 4 oder 8 (6, 12, 24, 48 dB je Oktave)
    Hochpass { f0: f64, ordnung: u32 },
    Tiefpass { f0: f64, ordnung: u32 },
    Kubik,
    Clip { schwelle: f64 },
    Tanh { drive: f64 },
    Kompressor { schwelle_db: f64, ratio: f64, knie_db: f64, attack_s: f64, release_s: f64, aufholung_db: f64, periode: u32 },
}

/// Warum sich ein Prüfgerät nicht anlegen lässt. Ohne Speicher auf dem Heap, damit auch der
/// Audio-Thread des Prüf-Plugins den Fehler bilden darf.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReferenzFehler {
    Abtastrate,
    /// f0 muss endlich und größer 0 sein und unter der halben Abtastrate liegen
    Frequenz { f0: f64, abtastrate: u32 },
    Guete { q: f64 },
    Gain { gain_db: f64 },
    Ordnung { ordnung: u32 },
    Verzoegerung { samples: u32 },
    ClipSchwelle { schwelle: f64 },
    Drive { drive: f64 },
    SchwelleDb { schwelle_db: f64 },
    Ratio { ratio: f64 },
    Knie { knie_db: f64 },
    Attack { attack_s: f64 },
    Release { release_s: f64 },
    Aufholung { aufholung_db: f64 },
    Periode { periode: u32 },
    /// Umstellen ohne Reservierung: der Vorrat des Geräts reicht nicht
    Vorrat { noetig: usize, vorhanden: usize },
}

impl fmt::Display for ReferenzFehler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            ReferenzFehler::Abtastrate => write!(f, "Abtastrate muss größer 0 sein"),
            ReferenzFehler::Frequenz { f0, abtastrate } => write!(f, "f0 = {f0} Hz ist ungültig: muss größer 0 und kleiner als die halbe Abtastrate ({} Hz) sein", abtastrate as f64 / 2.0),
            ReferenzFehler::Guete { q } => write!(f, "q = {q} ist ungültig: muss größer 0 sein"),
            ReferenzFehler::Gain { gain_db } => write!(f, "gain_db = {gain_db} ist ungültig: muss eine endliche Zahl sein"),
            ReferenzFehler::Ordnung { ordnung } => write!(f, "ordnung = {ordnung} ist ungültig: erlaubt sind 1, 2, 4, 8"),
            ReferenzFehler::Verzoegerung { samples } => write!(f, "samples = {samples} ist zu lang: höchstens {MAX_VERZOEGERUNG}"),
            ReferenzFehler::ClipSchwelle { schwelle } => write!(f, "schwelle = {schwelle} ist ungültig: muss größer 0 sein"),
            ReferenzFehler::Drive { drive } => write!(f, "drive = {drive} ist ungültig: muss größer 0 sein"),
            ReferenzFehler::SchwelleDb { schwelle_db } => write!(f, "schwelle_db = {schwelle_db} ist ungültig: muss eine endliche Zahl sein"),
            ReferenzFehler::Ratio { ratio } => write!(f, "ratio = {ratio} ist ungültig: muss mindestens 1 sein"),
            ReferenzFehler::Knie { knie_db } => write!(f, "knie_db = {knie_db} ist ungültig: muss mindestens 0 sein"),
            ReferenzFehler::Attack { attack_s } => write!(f, "attack_s = {attack_s} ist ungültig: muss größer 0 sein"),
            ReferenzFehler::Release { release_s } => write!(f, "release_s = {release_s} ist ungültig: muss größer 0 sein"),
            ReferenzFehler::Aufholung { aufholung_db } => write!(f, "aufholung_db = {aufholung_db} ist ungültig: muss eine endliche Zahl sein"),
            ReferenzFehler::Periode { periode } => write!(f, "periode = {periode} ist ungültig: muss durch 4 teilbar sein, mindestens 4, höchstens {MAX_PERIODE}"),
            ReferenzFehler::Vorrat { noetig, vorhanden } => write!(f, "das Gerät braucht {noetig} Samples Speicher je Kanal, vorgehalten sind {vorhanden}"),
        }
    }
}

impl std::error::Error for ReferenzFehler {}

impl From<ReferenzFehler> for String {
    fn from(e: ReferenzFehler) -> String {
        e.to_string()
    }
}

impl Referenz {
    /// Prüft die Werte für eine Abtastrate. Reserviert keinen Speicher.
    pub fn pruefen(&self, abtastrate: u32) -> Result<(), ReferenzFehler> {
        if abtastrate == 0 {
            return Err(ReferenzFehler::Abtastrate);
        }
        let frequenz = |f0: f64| if f0.is_finite() && f0 > 0.0 && f0 < abtastrate as f64 / 2.0 { Ok(()) } else { Err(ReferenzFehler::Frequenz { f0, abtastrate }) };
        match *self {
            Referenz::Durch | Referenz::Kubik => Ok(()),
            Referenz::Verzoegerung { samples } => {
                if samples > MAX_VERZOEGERUNG {
                    return Err(ReferenzFehler::Verzoegerung { samples });
                }
                Ok(())
            }
            Referenz::Glocke { f0, q, gain_db } | Referenz::TiefenShelf { f0, q, gain_db } | Referenz::HoehenShelf { f0, q, gain_db } => {
                frequenz(f0)?;
                if !(q.is_finite() && q > 0.0) {
                    return Err(ReferenzFehler::Guete { q });
                }
                if !gain_db.is_finite() {
                    return Err(ReferenzFehler::Gain { gain_db });
                }
                Ok(())
            }
            Referenz::Hochpass { f0, ordnung } | Referenz::Tiefpass { f0, ordnung } => {
                frequenz(f0)?;
                if !matches!(ordnung, 1 | 2 | 4 | 8) {
                    return Err(ReferenzFehler::Ordnung { ordnung });
                }
                Ok(())
            }
            Referenz::Clip { schwelle } => {
                if !(schwelle.is_finite() && schwelle > 0.0) {
                    return Err(ReferenzFehler::ClipSchwelle { schwelle });
                }
                Ok(())
            }
            Referenz::Tanh { drive } => {
                if !(drive.is_finite() && drive > 0.0) {
                    return Err(ReferenzFehler::Drive { drive });
                }
                Ok(())
            }
            Referenz::Kompressor { schwelle_db, ratio, knie_db, attack_s, release_s, aufholung_db, periode } => {
                if !schwelle_db.is_finite() {
                    return Err(ReferenzFehler::SchwelleDb { schwelle_db });
                }
                if !(ratio.is_finite() && ratio >= 1.0) {
                    return Err(ReferenzFehler::Ratio { ratio });
                }
                if !(knie_db.is_finite() && knie_db >= 0.0) {
                    return Err(ReferenzFehler::Knie { knie_db });
                }
                if !(attack_s.is_finite() && attack_s > 0.0) {
                    return Err(ReferenzFehler::Attack { attack_s });
                }
                if !(release_s.is_finite() && release_s > 0.0) {
                    return Err(ReferenzFehler::Release { release_s });
                }
                if !aufholung_db.is_finite() {
                    return Err(ReferenzFehler::Aufholung { aufholung_db });
                }
                if periode < 4 || periode % 4 != 0 || periode > MAX_PERIODE {
                    return Err(ReferenzFehler::Periode { periode });
                }
                Ok(())
            }
        }
    }

    /// Latenz in Samples, die das Gerät meldet: N bei der Verzögerung, sonst 0.
    pub fn latenz(&self) -> u32 {
        match *self {
            Referenz::Verzoegerung { samples } => samples,
            _ => 0,
        }
    }

    /// Speicher in Samples je Kanal, den das Gerät braucht (Verzögerung: N, Kompressor: P/4).
    pub fn speicher(&self) -> usize {
        match *self {
            Referenz::Verzoegerung { samples } => samples as usize,
            Referenz::Kompressor { periode, .. } => (periode / 4) as usize,
            _ => 0,
        }
    }

    /// Name der Geräteart für Anzeigen („Glocke“, „Tiefen-Shelf“ …).
    pub fn name(&self) -> &'static str {
        match self {
            Referenz::Durch => "Durchleitung",
            Referenz::Verzoegerung { .. } => "Verzögerung",
            Referenz::Glocke { .. } => "Glocke",
            Referenz::TiefenShelf { .. } => "Tiefen-Shelf",
            Referenz::HoehenShelf { .. } => "Höhen-Shelf",
            Referenz::Hochpass { .. } => "Hochpass",
            Referenz::Tiefpass { .. } => "Tiefpass",
            Referenz::Kubik => "Kubik",
            Referenz::Clip { .. } => "Clip",
            Referenz::Tanh { .. } => "Tanh",
            Referenz::Kompressor { .. } => "Kompressor",
        }
    }
}

/// Prüfgerät als Kandidat im selben Programm (ohne Plugin-Prozess).
///
/// Ungültige Werte der Beschreibung (f0 über der halben Abtastrate, Ordnung 3 …) melden
/// [`ReferenzKandidat::pruefen`], `neu_starten` und `rechnen` als Fehler.
pub struct ReferenzKandidat {
    referenz: Referenz,
    abtastrate: u32,
    blockgroesse: usize,
    zeiten: Vec<u64>,
    geraet: Result<Geraet, ReferenzFehler>,
}

impl ReferenzKandidat {
    pub fn neu(referenz: Referenz, abtastrate: u32, blockgroesse: usize) -> ReferenzKandidat {
        let geraet = Geraet::neu(&referenz, abtastrate);
        ReferenzKandidat { referenz, abtastrate, blockgroesse, zeiten: Vec::new(), geraet }
    }

    /// Wie [`ReferenzKandidat::neu`], lehnt aber ungültige Werte und Blockgröße 0 sofort ab.
    pub fn versuchen(referenz: Referenz, abtastrate: u32, blockgroesse: usize) -> Result<ReferenzKandidat, String> {
        let k = ReferenzKandidat::neu(referenz, abtastrate, blockgroesse);
        k.pruefen()?;
        Ok(k)
    }

    /// Sagt, ob sich mit diesem Kandidaten rechnen lässt.
    pub fn pruefen(&self) -> Result<(), String> {
        if self.blockgroesse == 0 {
            return Err("Prüfgerät: Blockgröße 0".into());
        }
        match &self.geraet {
            Ok(_) => Ok(()),
            Err(e) => Err(format!("Prüfgerät {}: {e}", self.referenz.name())),
        }
    }

    /// Die Beschreibung des Geräts.
    pub fn referenz(&self) -> &Referenz {
        &self.referenz
    }
}

impl Kandidat for ReferenzKandidat {
    fn info(&self) -> KandidatInfo {
        KandidatInfo { name: format!("Prüfgerät {}", self.referenz.name()), spec: format!("referenz:{}", serde_json::to_string(&self.referenz).unwrap()), ..Default::default() }
    }
    fn abtastrate(&self) -> u32 {
        self.abtastrate
    }
    fn blockgroesse(&self) -> usize {
        self.blockgroesse
    }
    fn latenz(&mut self) -> u32 {
        self.referenz.latenz()
    }
    fn neu_starten(&mut self) -> Result<(), String> {
        self.geraet = Geraet::neu(&self.referenz, self.abtastrate);
        self.zeiten.clear();
        self.pruefen()
    }
    fn rechnen(&mut self, ein: &Stereo) -> Result<Stereo, String> {
        self.pruefen()?;
        if ein.l.len() != ein.r.len() {
            return Err(format!("Prüfgerät: Kanäle ungleich lang ({} und {} Samples)", ein.l.len(), ein.r.len()));
        }
        let Ok(geraet) = self.geraet.as_mut() else { unreachable!("pruefen war erfolgreich") };
        let mut aus = ein.clone();
        self.zeiten.clear();
        for (l, r) in aus.l.chunks_mut(self.blockgroesse).zip(aus.r.chunks_mut(self.blockgroesse)) {
            let t0 = std::time::Instant::now();
            geraet.rechnen(l, r);
            self.zeiten.push(t0.elapsed().as_nanos() as u64);
        }
        Ok(aus)
    }
    fn blockzeiten_ns(&self) -> &[u64] {
        &self.zeiten
    }
    fn parameter(&mut self) -> Result<Vec<Parameter>, String> {
        Ok(Vec::new())
    }
    fn parameter_setzen(&mut self, _: u32, _: f64) -> Result<(), String> {
        Err("Prüfgeräte haben keine Parameter; die Werte stehen in der Beschreibung".into())
    }
    fn parameter_setzen_text(&mut self, _: u32, _: &str) -> Result<(), String> {
        Err("Prüfgeräte haben keine Parameter; die Werte stehen in der Beschreibung".into())
    }
    fn parameter_text(&mut self, _: u32, _: f64) -> Result<String, String> {
        Err("Prüfgeräte haben keine Parameter".into())
    }
    fn zustand_holen(&mut self) -> Result<Vec<u8>, String> {
        Ok(serde_json::to_vec(&self.referenz).unwrap())
    }
    /// Zustand = JSON einer [`Referenz`]. Ungültige Werte werden abgelehnt; das Gerät bleibt
    /// dann, wie es war.
    fn zustand_setzen(&mut self, daten: &[u8]) -> Result<(), String> {
        let referenz: Referenz = serde_json::from_slice(daten).map_err(|e| format!("Prüfgerät: Zustand ist keine Beschreibung eines Prüfgeräts: {e}"))?;
        referenz.pruefen(self.abtastrate).map_err(|e| format!("Prüfgerät {}: {e}", referenz.name()))?;
        self.referenz = referenz;
        self.neu_starten()
    }
}
