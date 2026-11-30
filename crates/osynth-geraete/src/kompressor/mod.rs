//! Kompressor (OSY-58) mit sieben Schaltungstypen, Limiter, Verzerrung, Mix, Auto Gain und
//! Sidechain-Filter.
//!
//! PLATZHALTER: Dieses Gerät reicht das Signal durch. Das Paket „Kompressor-DSP“ ersetzt es.
//! [`kennlinie_db`] gilt als Vertrag für die Oberfläche (Kurven-Anzeige); das Paket darf die
//! Rechnung verfeinern, die Signatur bleibt.
use crate::{Anzeige, Geraet};
use osynth_modell::KompEinstellung;

pub struct Kompressor {}

impl Kompressor {
    pub fn neu(abtastrate: f64, max_block: usize) -> Kompressor {
        let _ = (abtastrate, max_block);
        Kompressor {}
    }
}

impl Geraet for Kompressor {
    fn parameter(&mut self, _id: u32, _wert: f64) {}

    fn einrasten(&mut self) {}

    fn prozess(&mut self, _l: &mut [f32], _r: &mut [f32], _sidechain: Option<[&[f32]; 2]>, _anzeige: &Anzeige) {}

    fn zuruecksetzen(&mut self) {}
}

/// Größte Kniebreite in dB (bei `knee == 1`). Annahme, bis die Recherche Genaueres belegt.
pub const KNIE_MAX_DB: f64 = 30.0;

/// Statische Kennlinie: Pegel hinter der Kompression (ohne Make-up, Auto Gain, Limiter und
/// Mix) zum Pegel `ein_db` am Detektor, beides dBFS. Weiches Knie nach Giannoulis, Massberg,
/// Reiss (JAES 2012) mit der Kniebreite `knee · KNIE_MAX_DB`.
pub fn kennlinie_db(e: &KompEinstellung, ein_db: f64) -> f64 {
    let (t, r, w) = (e.schwelle_db, e.ratio.max(1.0), e.knee.clamp(0.0, 1.0) * KNIE_MAX_DB);
    let d = ein_db - t;
    if 2.0 * d < -w {
        ein_db
    } else if 2.0 * d.abs() <= w && w > 0.0 {
        ein_db + (1.0 / r - 1.0) * (d + w / 2.0).powi(2) / (2.0 * w)
    } else {
        t + d / r
    }
}

/// Pegelminderung in dB (≥ 0) zum Pegel `ein_db` am Detektor.
pub fn minderung_db(e: &KompEinstellung, ein_db: f64) -> f64 {
    ein_db - kennlinie_db(e, ein_db)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kennlinie() {
        let mut e = KompEinstellung { schwelle_db: -20.0, ratio: 4.0, knee: 0.0, ..Default::default() };
        assert_eq!(kennlinie_db(&e, -30.0), -30.0);
        assert_eq!(kennlinie_db(&e, 0.0), -15.0);
        assert_eq!(minderung_db(&e, 0.0), 15.0);
        // weiches Knie: stetig, unterhalb der harten Kurve, außerhalb des Knies gleich
        e.knee = 0.5;
        let w = 0.5 * KNIE_MAX_DB;
        assert!(kennlinie_db(&e, -20.0) < -20.0);
        assert_eq!(kennlinie_db(&e, -20.0 - w), -20.0 - w);
        assert!((kennlinie_db(&e, -20.0 + w / 2.0) - (-20.0 + w / 8.0)).abs() < 1e-9);
        let mut vor = kennlinie_db(&e, -60.0);
        for i in 1..600 {
            let y = kennlinie_db(&e, -60.0 + i as f64 * 0.1);
            assert!(y >= vor && y - vor < 0.11, "stetig und steigend");
            vor = y;
        }
        // Ratio 1: nichts
        e.ratio = 1.0;
        assert_eq!(kennlinie_db(&e, -3.0), -3.0);
    }
}
