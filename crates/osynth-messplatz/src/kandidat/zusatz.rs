//! Zusatzsignal vor einem Kandidaten: `zusatz+<beschreibung>` legt auf das Testsignal des Plans
//! feste Töne (ein Kamm aus vielen leisen Tönen und bis zu vier einzelne), bevor der innere
//! Kandidat rechnet. Alles andere reicht er durch.
//!
//! ## Wozu
//! Die Messarten des Messplatzes senden einen einzelnen Ton. Für dynamische und spektrale Bänder
//! eines EQ braucht man mehrere zugleich: Der Ton des Plans löst das Band aus, der leise Kamm
//! zeigt, welche Kurve das Band in diesem Augenblick wirklich hat (Ausgang durch Eingang je
//! Kammton), ein zweiter lauter Ton zeigt, ob jede Teilkomponente für sich geregelt wird. Die
//! Auswertung der Messart läuft unverändert auf dem Ton des Plans; die Zusatztöne wertet man
//! aus den Rohdaten aus (`rohdaten`, Werkzeug `tools/messplatz/q2_auswerten.py`).
//!
//! ## Einstellen
//! Die Zusatztöne sind Parameter mit eigenen IDs ab [`BASIS`], gesetzt wie jeder andere
//! (`text`: der Wert als Zahl; `normiert`: 0…1 über den Bereich in der Tabelle). So lassen sie
//! sich in einer Messreihe je Fall ändern, ohne den Kandidaten neu zu öffnen.
//!
//! | ID | Name | Bereich | Vorgabe |
//! |---|---|---|---|
//! | `BASIS + 0` | Zusatz Kamm Start | 0 … 24000 Hz | 0 |
//! | `BASIS + 1` | Zusatz Kamm Ende | 0 … 24000 Hz | 0 |
//! | `BASIS + 2` | Zusatz Kamm Anzahl | 0 … 1000 (0 = kein Kamm) | 0 |
//! | `BASIS + 3` | Zusatz Kamm Pegel | −200 … 0 dBFS je Ton | −200 |
//! | `BASIS + 4` | Zusatz Kamm Teilung | 0 = gleiche Abstände in Hz, 1 = gleiche Verhältnisse | 0 |
//! | `BASIS + 10 + 2·i` | Zusatz Ton i Frequenz (i = 0 … 3) | 0 … 24000 Hz (0 = aus) | 0 |
//! | `BASIS + 11 + 2·i` | Zusatz Ton i Pegel | −200 … 0 dBFS | −200 |
//!
//! ## Signal
//! Alle Frequenzen sind ganze Hertz (gerundet, [`kamm_frequenzen`]); ein Fenster von einer
//! Sekunde enthält also von jedem Ton ganze Perioden. Ton `k` des Kamms:
//! `a · sin(2π · f_k · n / fs + π · k² / N)` (Phasen nach Schroeder, damit die Summe keine hohe
//! Spitze hat), einzelne Töne mit Phase 0. `n` zählt ab dem letzten [`Kandidat::neu_starten`].
//! Beide Kanäle bekommen dasselbe. [`Kandidat::zustand_setzen`] schaltet alle Zusatztöne aus.
use super::{Kandidat, Parameter};
use crate::aufnahme::{KandidatInfo, ParamStand, Stereo};
use std::f64::consts::PI;

/// Erste ID der Zusatz-Parameter (über allen IDs, die Plugins benutzen).
pub const BASIS: u32 = 2_000_000_000;
/// Zahl der einzelnen Töne.
pub const TOENE: usize = 4;

const K_START: u32 = 0;
const K_ENDE: u32 = 1;
const K_ANZAHL: u32 = 2;
const K_PEGEL: u32 = 3;
const K_TEILUNG: u32 = 4;
const T_BASIS: u32 = 10;

/// Die Frequenzen des Kamms in ganzen Hertz, aufsteigend, jede höchstens einmal.
/// `teilung_log`: gleiche Verhältnisse statt gleicher Abstände.
pub fn kamm_frequenzen(start: f64, ende: f64, anzahl: usize, teilung_log: bool) -> Vec<u32> {
    let mut aus: Vec<u32> = Vec::new();
    if anzahl == 0 || !(start >= 1.0) || !(ende >= start) {
        return aus;
    }
    for k in 0..anzahl {
        let t = if anzahl > 1 { k as f64 / (anzahl - 1) as f64 } else { 0.0 };
        let f = if teilung_log { start * (ende / start).powf(t) } else { start + (ende - start) * t };
        let f = (f + 0.5).floor() as u32;
        if aus.last() != Some(&f) {
            aus.push(f);
        }
    }
    aus
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Werte {
    kamm_start: f64,
    kamm_ende: f64,
    kamm_anzahl: f64,
    kamm_pegel: f64,
    kamm_teilung: f64,
    ton: [(f64, f64); TOENE],
}

impl Default for Werte {
    fn default() -> Self {
        Werte { kamm_start: 0.0, kamm_ende: 0.0, kamm_anzahl: 0.0, kamm_pegel: -200.0, kamm_teilung: 0.0, ton: [(0.0, -200.0); TOENE] }
    }
}

/// (Name, kleinster Wert, größter Wert) eines Zusatz-Parameters; `None` = ID nicht belegt.
fn beschreibung(k: u32) -> Option<(String, f64, f64)> {
    Some(match k {
        K_START => ("Zusatz Kamm Start".into(), 0.0, 24_000.0),
        K_ENDE => ("Zusatz Kamm Ende".into(), 0.0, 24_000.0),
        K_ANZAHL => ("Zusatz Kamm Anzahl".into(), 0.0, 1000.0),
        K_PEGEL => ("Zusatz Kamm Pegel".into(), -200.0, 0.0),
        K_TEILUNG => ("Zusatz Kamm Teilung".into(), 0.0, 1.0),
        k if (T_BASIS..T_BASIS + 2 * TOENE as u32).contains(&k) => {
            let i = (k - T_BASIS) / 2;
            if (k - T_BASIS) % 2 == 0 { (format!("Zusatz Ton {i} Frequenz"), 0.0, 24_000.0) } else { (format!("Zusatz Ton {i} Pegel"), -200.0, 0.0) }
        }
        _ => return None,
    })
}

const ALLE_K: [u32; 5 + 2 * TOENE] = [K_START, K_ENDE, K_ANZAHL, K_PEGEL, K_TEILUNG, 10, 11, 12, 13, 14, 15, 16, 17];

impl Werte {
    fn feld(&mut self, k: u32) -> Option<&mut f64> {
        Some(match k {
            K_START => &mut self.kamm_start,
            K_ENDE => &mut self.kamm_ende,
            K_ANZAHL => &mut self.kamm_anzahl,
            K_PEGEL => &mut self.kamm_pegel,
            K_TEILUNG => &mut self.kamm_teilung,
            k if (T_BASIS..T_BASIS + 2 * TOENE as u32).contains(&k) => {
                let t = &mut self.ton[((k - T_BASIS) / 2) as usize];
                if (k - T_BASIS) % 2 == 0 { &mut t.0 } else { &mut t.1 }
            }
            _ => return None,
        })
    }

    fn wert(&self, k: u32) -> Option<f64> {
        let mut kopie = *self;
        kopie.feld(k).map(|w| *w)
    }

    /// (Frequenz in Hz, Amplitude, Phase) aller Töne.
    fn toene(&self) -> Vec<(u32, f64, f64)> {
        let mut aus = Vec::new();
        let kamm = kamm_frequenzen(self.kamm_start, self.kamm_ende, self.kamm_anzahl as usize, self.kamm_teilung >= 0.5);
        let n = kamm.len().max(1) as f64;
        let a = 10f64.powf(self.kamm_pegel / 20.0);
        for (k, f) in kamm.iter().enumerate() {
            aus.push((*f, a, PI * (k * k) as f64 / n));
        }
        for (f, pegel) in self.ton {
            if f >= 1.0 {
                aus.push(((f + 0.5).floor() as u32, 10f64.powf(pegel / 20.0), 0.0));
            }
        }
        aus
    }
}

fn zahl_text(w: f64) -> String {
    if w == w.trunc() { format!("{w:.0}") } else { format!("{w}") }
}

/// Ein Kandidat mit Zusatztönen auf dem Eingang. Siehe die Doku des Moduls.
pub struct ZusatzKandidat {
    innen: Box<dyn Kandidat>,
    werte: Werte,
    /// gesetzte Zusatz-Parameter in der Reihenfolge des letzten Setzens
    gesetzt: Vec<ParamStand>,
    /// Samples seit dem letzten `neu_starten`
    position: u64,
}

impl ZusatzKandidat {
    pub fn neu(innen: Box<dyn Kandidat>) -> ZusatzKandidat {
        ZusatzKandidat { innen, werte: Werte::default(), gesetzt: Vec::new(), position: 0 }
    }

    fn setzen(&mut self, id: u32, wert: f64) -> Result<(), String> {
        let k = id - BASIS;
        let (name, min, max) = beschreibung(k).ok_or_else(|| format!("Zusatz: Parameter {id} gibt es nicht"))?;
        if !wert.is_finite() || wert < min || wert > max {
            return Err(format!("„{name}“: {wert} liegt außerhalb von {min} … {max}"));
        }
        *self.werte.feld(k).expect("beschrieben") = wert;
        self.gesetzt.retain(|p| p.id != id);
        self.gesetzt.push(ParamStand { id, name, normiert: (wert - min) / (max - min), text: zahl_text(wert) });
        Ok(())
    }
}

impl Kandidat for ZusatzKandidat {
    fn info(&self) -> KandidatInfo {
        let mut i = self.innen.info();
        i.spec = format!("zusatz+{}", i.spec);
        i.parameter.extend(self.gesetzt.iter().cloned());
        i
    }
    fn abtastrate(&self) -> u32 {
        self.innen.abtastrate()
    }
    fn blockgroesse(&self) -> usize {
        self.innen.blockgroesse()
    }
    fn latenz(&mut self) -> u32 {
        self.innen.latenz()
    }
    fn neu_starten(&mut self) -> Result<(), String> {
        self.position = 0;
        self.innen.neu_starten()
    }
    fn rechnen(&mut self, ein: &Stereo) -> Result<Stereo, String> {
        self.rechnen_mit(ein, None)
    }
    fn hat_sidechain(&mut self) -> bool {
        self.innen.hat_sidechain()
    }
    /// Die Zusatztöne liegen auf dem Hauptsignal; die Sidechain geht unverändert durch.
    fn rechnen_mit(&mut self, ein: &Stereo, sidechain: Option<&Stereo>) -> Result<Stereo, String> {
        let toene = self.werte.toene();
        let start = self.position;
        self.position += ein.len() as u64;
        if toene.is_empty() {
            return self.innen.rechnen_mit(ein, sidechain);
        }
        let fs = self.innen.abtastrate().max(1) as u64;
        let mut mit = ein.clone();
        for i in 0..ein.len() {
            let n = start + i as u64;
            let mut s = 0.0f64;
            for (f, a, phase) in &toene {
                s += a * (2.0 * PI * ((*f as u64 * n) % fs) as f64 / fs as f64 + phase).sin();
            }
            mit.l[i] = (mit.l[i] as f64 + s) as f32;
            mit.r[i] = (mit.r[i] as f64 + s) as f32;
        }
        self.innen.rechnen_mit(&mit, sidechain)
    }
    fn blockzeiten_ns(&self) -> &[u64] {
        self.innen.blockzeiten_ns()
    }
    fn cpu_sekunden(&self) -> Option<f64> {
        self.innen.cpu_sekunden()
    }
    fn parameter(&mut self) -> Result<Vec<Parameter>, String> {
        let mut liste = self.innen.parameter()?;
        for k in ALLE_K {
            let (name, min, max) = beschreibung(k).expect("belegt");
            let w = self.werte.wert(k).expect("belegt");
            let standard = Werte::default().wert(k).expect("belegt");
            liste.push(Parameter { id: BASIS + k, name, wert: (w - min) / (max - min), standard: (standard - min) / (max - min), text: zahl_text(w), stufen: 0 });
        }
        Ok(liste)
    }
    fn parameter_setzen(&mut self, id: u32, normiert: f64) -> Result<(), String> {
        if id < BASIS {
            return self.innen.parameter_setzen(id, normiert);
        }
        if !(0.0..=1.0).contains(&normiert) {
            return Err(format!("Parameter {id}: normierter Wert {normiert} liegt nicht in 0…1"));
        }
        let (_, min, max) = beschreibung(id - BASIS).ok_or_else(|| format!("Zusatz: Parameter {id} gibt es nicht"))?;
        self.setzen(id, min + normiert * (max - min))
    }
    fn parameter_setzen_text(&mut self, id: u32, text: &str) -> Result<(), String> {
        if id < BASIS {
            return self.innen.parameter_setzen_text(id, text);
        }
        let w: f64 = text.trim().replace(',', ".").replace('−', "-").parse().map_err(|_| format!("Zusatz-Parameter {id}: „{text}“ ist keine Zahl"))?;
        self.setzen(id, w)
    }
    fn parameter_text(&mut self, id: u32, normiert: f64) -> Result<String, String> {
        if id < BASIS {
            return self.innen.parameter_text(id, normiert);
        }
        let (_, min, max) = beschreibung(id - BASIS).ok_or_else(|| format!("Zusatz: Parameter {id} gibt es nicht"))?;
        Ok(zahl_text(min + normiert.clamp(0.0, 1.0) * (max - min)))
    }
    fn zustand_holen(&mut self) -> Result<Vec<u8>, String> {
        self.innen.zustand_holen()
    }
    fn zustand_setzen(&mut self, daten: &[u8]) -> Result<(), String> {
        self.werte = Werte::default();
        self.gesetzt.clear();
        self.innen.zustand_setzen(daten)
    }
    fn halten(&mut self, an: bool) {
        self.innen.halten(an)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kandidat::FnKandidat;

    fn durch() -> ZusatzKandidat {
        ZusatzKandidat::neu(Box::new(FnKandidat::neu(48_000, 512, 0, Box::new(|| |_: &mut [f32], _: &mut [f32]| {}))))
    }

    /// Amplitude des Tons `f` (ganze Hz) in einer Sekunde Signal.
    fn amplitude(x: &[f32], f: u32) -> f64 {
        let n = x.len() as f64;
        let (mut s, mut c) = (0.0, 0.0);
        for (i, v) in x.iter().enumerate() {
            let w = 2.0 * PI * f as f64 * i as f64 / n;
            s += *v as f64 * w.sin();
            c += *v as f64 * w.cos();
        }
        2.0 * (s * s + c * c).sqrt() / n
    }

    #[test]
    fn frequenzen_des_kamms_sind_ganze_hertz_und_einmalig() {
        assert_eq!(kamm_frequenzen(100.0, 200.0, 5, false), vec![100, 125, 150, 175, 200]);
        assert_eq!(kamm_frequenzen(100.0, 1600.0, 5, true), vec![100, 200, 400, 800, 1600]);
        // enge Teilung in den Tiefen: gerundet fallen Töne zusammen und bleiben einmal stehen
        assert_eq!(kamm_frequenzen(20.0, 22.0, 5, false), vec![20, 21, 22]);
        assert!(kamm_frequenzen(0.0, 100.0, 5, false).is_empty());
        assert!(kamm_frequenzen(100.0, 50.0, 5, false).is_empty());
        assert!(kamm_frequenzen(100.0, 200.0, 0, false).is_empty());
        assert_eq!(kamm_frequenzen(440.0, 440.0, 1, true), vec![440]);
    }

    #[test]
    fn ohne_zusatz_geht_das_signal_unveraendert_durch() {
        let mut k = durch();
        let ein = Stereo::doppelt((0..1000).map(|i| (i as f32 * 0.01).sin()).collect());
        assert_eq!(k.rechnen(&ein).unwrap(), ein);
    }

    #[test]
    fn kamm_und_toene_liegen_mit_ihrem_pegel_auf_dem_eingang() {
        let mut k = durch();
        k.parameter_setzen_text(BASIS + K_START, "500").unwrap();
        k.parameter_setzen_text(BASIS + K_ENDE, "2000").unwrap();
        k.parameter_setzen_text(BASIS + K_ANZAHL, "16").unwrap();
        k.parameter_setzen_text(BASIS + K_PEGEL, "-60").unwrap();
        k.parameter_setzen_text(BASIS + T_BASIS, "3000").unwrap();
        k.parameter_setzen_text(BASIS + T_BASIS + 1, "-20").unwrap();
        k.neu_starten().unwrap();
        // der Plan liefert einen Ton bei 1 kHz mit 0,25; in zwei Stücken gerechnet
        let plan: Vec<f32> = (0..48_000).map(|i| (0.25 * (2.0 * PI * 1000.0 * i as f64 / 48_000.0).sin()) as f32).collect();
        let a = k.rechnen(&Stereo::doppelt(plan[..20_000].to_vec())).unwrap();
        let b = k.rechnen(&Stereo::doppelt(plan[20_000..].to_vec())).unwrap();
        let aus: Vec<f32> = a.l.iter().chain(&b.l).copied().collect();
        assert_eq!(a.l, a.r);
        for f in kamm_frequenzen(500.0, 2000.0, 16, false) {
            if f != 1000 {
                assert!((amplitude(&aus, f) - 1e-3).abs() < 1e-6, "{f} Hz: {}", amplitude(&aus, f));
            }
        }
        // 1 kHz: Ton des Plans plus Kammton (Phase des Kammtons ist nicht 0)
        assert!((amplitude(&aus, 1000) - 0.25).abs() < 1.1e-3);
        assert!((amplitude(&aus, 3000) - 0.1).abs() < 1e-6);
        assert!(amplitude(&aus, 2500) < 1e-6);
        // die Spitze des Kamms bleibt klein (Schroeder-Phasen): unter der halben Summe der Amplituden
        let mut nur = durch();
        nur.parameter_setzen_text(BASIS + K_START, "500").unwrap();
        nur.parameter_setzen_text(BASIS + K_ENDE, "2000").unwrap();
        nur.parameter_setzen_text(BASIS + K_ANZAHL, "151").unwrap();
        nur.parameter_setzen_text(BASIS + K_PEGEL, "-60").unwrap();
        let y = nur.rechnen(&Stereo::stille(48_000)).unwrap();
        let spitze = y.l.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(spitze < 0.5 * 151.0 * 1e-3, "Spitze {spitze}");
    }

    #[test]
    fn info_nennt_die_zusatztoene_und_der_zustand_schaltet_sie_aus() {
        let mut k = durch();
        k.parameter_setzen(BASIS + K_PEGEL, 0.75).unwrap();
        k.parameter_setzen_text(BASIS + T_BASIS + 2, "440").unwrap();
        let i = k.info();
        assert_eq!(i.spec, "zusatz+fn");
        assert_eq!(i.parameter.len(), 2);
        assert_eq!((i.parameter[0].name.as_str(), i.parameter[0].text.as_str()), ("Zusatz Kamm Pegel", "-50"));
        assert_eq!((i.parameter[1].name.as_str(), i.parameter[1].text.as_str()), ("Zusatz Ton 1 Frequenz", "440"));
        assert!(k.parameter_setzen_text(BASIS + K_ANZAHL, "2000").is_err());
        assert!(k.parameter_setzen_text(BASIS + 99, "1").is_err());
        assert_eq!(k.parameter().unwrap().len(), ALLE_K.len());
        // der innere Kandidat hat keinen Zustand: Fehler, aber die Zusatztöne sind aus
        assert!(k.zustand_setzen(b"x").is_err());
        assert!(k.info().parameter.is_empty());
        let ein = Stereo::stille(100);
        assert_eq!(k.rechnen(&ein).unwrap(), ein);
    }
}
