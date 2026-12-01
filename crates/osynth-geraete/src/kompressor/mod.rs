//! Kompressor (OSY-58) mit sieben Schaltungstypen, Limiter, Verzerrung, Mix, Auto Gain,
//! Auto-Release und Sidechain-Filter.
//!
//! | Datei | Inhalt |
//! |---|---|
//! | [`schaltung`] | die sieben Typen als Tabelle (die Stelle zum Nachjustieren), welche Regler je Typ wirken |
//! | [`kennlinie`] | statische Kennlinie (Schwelle, Ratio, Knie, Reduktionsgrenze), Auto Gain |
//! | `kern` | der Signalweg: Detektor, Ballistik, Faktor, Färbung, Make-up, Verzerrung, Mix, Limiter |
//! | [`faerbung`] | ungerade Harmonische der Typen als Zusatz zum unveränderten Signal |
//! | [`verzerrung`] | Clipper Weich/Hart/Clip mit 8-facher Überabtastung und ADAA |
//! | [`limiter`] | Limiter ohne Latenz |
//! | `naht` | Glättung und Sidechain-Filter (Naht zu den Bausteinen von Paket Q) |
//!
//! ## Vertrag für die Oberfläche
//! * [`kennlinie_db`] und [`minderung_db`]: die Kurve, die der Klang auch wirklich fährt
//!   (je Typ mit seinem Knie, seinem Ratio-Gesetz und seiner Reduktionsgrenze).
//! * [`regler_verfuegbar`]: welche Regler bei welchem Typ wirken.
//! * [`auto_gain_db`]: der Wert, den Auto Gain gerade addiert (für die Anzeige am Regler).
//!
//! ## Latenz
//! 0 Samples in jeder Einstellung.
use osynth_modell::KompEinstellung;

pub mod faerbung;
pub mod kennlinie;
mod kern;
pub mod limiter;
mod naht;
pub mod schaltung;
pub mod verzerrung;

pub use kennlinie::{Kennlinie, auto_gain_db};
pub use kern::Kompressor;
pub use schaltung::{KNIE_MAX_DB, Schaltung, regler_verfuegbar};

/// Statische Kennlinie: Pegel hinter der Kompression (ohne Make-up, Auto Gain, Verzerrung,
/// Limiter und Mix) zum Pegel `ein_db` am Detektor, beides dBFS. Gilt für den Schaltungstyp
/// aus `e`: Knie (fest oder vom Regler), wirksame Ratio und Reduktionsgrenze des Typs sind
/// eingerechnet. „Pegel am Detektor“ heißt: Spitzenwert bei den Peak-Typen, Effektivwert bei
/// RMS (ein Sinus misst dort 3 dB weniger als seine Spitze).
pub fn kennlinie_db(e: &KompEinstellung, ein_db: f64) -> f64 {
    ein_db - minderung_db(e, ein_db)
}

/// Pegelminderung in dB (≥ 0) zum Pegel `ein_db` am Detektor.
pub fn minderung_db(e: &KompEinstellung, ein_db: f64) -> f64 {
    Kennlinie::aus(e).minderung(ein_db)
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::KompTyp;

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
        // Ratio 1: nichts
        e.ratio = 1.0;
        assert_eq!(kennlinie_db(&e, -3.0), -3.0);
    }

    #[test]
    fn kennlinie_jedes_typs_ist_stetig_steigend_und_haelt_die_grenze() {
        for typ in KompTyp::ALLE {
            for (ratio, knee, schwelle) in [(2.0, 0.7, -20.0), (30.0, 0.0, -50.0), (1.4, 1.0, -30.0), (8.0, 0.3, -10.0)] {
                let e = KompEinstellung { typ, schwelle_db: schwelle, ratio, knee, ..Default::default() };
                let grenze = Schaltung::von(typ).grenze_db(ratio);
                let mut vor = kennlinie_db(&e, -80.0);
                assert_eq!(vor, -80.0, "{typ:?}: weit unter der Schwelle unverändert");
                for i in 1..=1100 {
                    let x = -80.0 + i as f64 * 0.1;
                    let y = kennlinie_db(&e, x);
                    assert!(y >= vor - 1e-12 && y - vor < 0.1 + 1e-9, "{typ:?} R {ratio}: stetig und steigend bei {x}");
                    assert!(x - y <= grenze + 1e-9 && x - y >= -1e-12, "{typ:?}: Minderung {} über der Grenze {grenze}", x - y);
                    vor = y;
                }
            }
        }
        // die Grenzen werden mit 30:1 und tiefster Schwelle erreicht (Vorbild: 48/36/26/44/48/19/41 dB)
        for (typ, soll) in KompTyp::ALLE.into_iter().zip([48.0, 36.0, 26.0, 44.0, 48.0, 19.0, 41.0]) {
            let e = KompEinstellung { typ, schwelle_db: -50.0, ratio: 30.0, knee: 0.0, ..Default::default() };
            let g = minderung_db(&e, 30.0);
            assert!(g <= soll && g > soll - 3.0, "{typ:?}: größte Minderung {g} statt {soll}");
        }
    }
}
