//! Die acht Stile des Limiters als Daten: Einstellung der Hüllstufe und der Transientenstufe.
//!
//! Die Zahlen sind an den Messungen des Vorbilds ausgeglichen (Paket L,
//! `docs/messungen/messplatz/l-limiter/bericht.md`): je Stil die Pegelminderung nach
//! Überschreitungen von 1 ms bis 3 s bei mehreren Stellungen von Attack und Release (M für das
//! Ziel, A für das Modell).
//!
//! | eigener Stil | gemessen an | Detektor | Transientenstufe |
//! |---|---|---|---|
//! | Transparent | Transparent | Betrag | Lookahead-Regler |
//! | Wuchtig | Punchy | Betrag | Lookahead-Regler |
//! | Druckvoll | Dynamic | Betrag | Lookahead-Regler |
//! | Ausgewogen | Allround | Betrag | Lookahead-Regler |
//! | Laut | Aggressive | Hüllkurve | Lookahead-Regler |
//! | Klar | Modern | Hüllkurve | fest kurz |
//! | Gruppe | Bus | Hüllkurve | Lookahead-Regler |
//! | Sanft | Safe | Hüllkurve | fest lang |
use super::huellstufe::{Folger, HuellProfil};
use osynth_modell::LimiterStil;

/// Einstellung eines Stils.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StilProfil {
    pub huell: HuellProfil,
    /// Vorausschau der Transientenstufe in ms: `la_fest + la_faktor · Lookahead-Regler`
    pub la_fest_ms: f64,
    pub la_faktor: f64,
    /// Hüllkurven-Detektor: füllt die Lücken zwischen den Halbwellen eines Tons, die
    /// Minderung bleibt dann über die Schwingung konstant (kein Klirr durch die Regelung)
    pub huellkurve: bool,
}

const fn f(anteil: f64, an: [f64; 3], ab: [f64; 3], halt: [f64; 3], halt_lade_ms: f64) -> Folger {
    Folger { anteil, an, ab, halt, halt_lade_ms }
}

impl StilProfil {
    pub fn von(stil: LimiterStil) -> StilProfil {
        match stil {
            LimiterStil::Transparent => StilProfil {
                huell: HuellProfil { folger: [f(1.0, [0.0, 0.30, 1.0], [17.5, 0.33, 1.0], [8.0, 0.0, 1.0], 0.0), Folger::AUS, Folger::AUS], mangel: 0.205, mangel_ms: 215.0 },
                la_fest_ms: 0.0,
                la_faktor: 1.0,
                huellkurve: false,
            },
            LimiterStil::Wuchtig => StilProfil {
                huell: HuellProfil {
                    folger: [f(1.0, [7.5, 0.0, 1.0], [3.0, 0.012, 1.0], [0.0, 0.0, 1.0], 0.0), f(1.0, [0.0, 0.25, 1.0], [10.0, 0.25, 1.0], [10.0, 0.0, 1.0], 0.0), f(0.9, [150.0, 0.0, 1.0], [0.0, 1.0, 1.0], [0.0, 0.0, 1.0], 0.0)],
                    mangel: 0.0,
                    mangel_ms: 100.0,
                },
                la_fest_ms: 0.0,
                la_faktor: 1.0,
                huellkurve: false,
            },
            LimiterStil::Druckvoll => StilProfil {
                huell: HuellProfil { folger: [f(0.93, [0.0, 0.13, 1.0], [15.0, 0.14, 1.0], [10.0, 0.0, 1.0], 0.0), Folger::AUS, Folger::AUS], mangel: 0.3, mangel_ms: 300.0 },
                la_fest_ms: 0.0,
                la_faktor: 1.0,
                huellkurve: false,
            },
            LimiterStil::Ausgewogen => StilProfil {
                huell: HuellProfil { folger: [f(1.0, [0.0, 0.4, 1.0], [3.0, 0.42, 1.0], [0.0, 0.6, 1.0], 100.0), Folger::AUS, Folger::AUS], mangel: 0.0, mangel_ms: 100.0 },
                la_fest_ms: 0.0,
                la_faktor: 1.0,
                huellkurve: false,
            },
            LimiterStil::Laut => StilProfil {
                huell: HuellProfil { folger: [f(1.0, [0.0, 0.15, 1.0], [15.0, 0.3, 1.0], [0.0, 0.5, 1.0], 100.0), Folger::AUS, Folger::AUS], mangel: 0.0, mangel_ms: 100.0 },
                la_fest_ms: 0.0,
                la_faktor: 1.0,
                huellkurve: true,
            },
            LimiterStil::Klar => StilProfil {
                huell: HuellProfil {
                    folger: [f(1.0, [0.0, 0.13, 1.0], [60.0, 0.2, 1.0], [15.0, 0.0, 1.0], 0.0), f(1.0, [300.0, 0.0, 1.0], [100.0, 0.8, 1.0], [0.0, 0.0, 1.0], 0.0), Folger::AUS],
                    mangel: 0.0,
                    mangel_ms: 100.0,
                },
                la_fest_ms: 0.5,
                la_faktor: 0.0,
                huellkurve: true,
            },
            LimiterStil::Gruppe => StilProfil {
                huell: HuellProfil {
                    folger: [f(0.3, [1.0, 0.0, 1.0], [20.0, 0.15, 1.0], [0.0, 0.0, 1.0], 0.0), f(1.0, [0.0, 0.12, 1.0], [20.0, 0.25, 1.0], [10.0, 0.0, 1.0], 0.0), Folger::AUS],
                    mangel: 0.1,
                    mangel_ms: 100.0,
                },
                la_fest_ms: 0.0,
                la_faktor: 1.0,
                huellkurve: true,
            },
            LimiterStil::Sanft => StilProfil {
                huell: HuellProfil {
                    folger: [f(1.0, [0.0, 0.0, 1.0], [5.0, 0.008, 1.0], [1.0, 0.0, 1.0], 0.0), f(0.15, [2.0, 0.0, 1.0], [300.0, 1.0, 1.0], [0.0, 0.0, 1.0], 0.0), f(1.0, [250.0, 0.0, 1.0], [100.0, 0.8, 1.0], [0.0, 0.0, 1.0], 0.0)],
                    mangel: 0.0,
                    mangel_ms: 100.0,
                },
                la_fest_ms: 5.0,
                la_faktor: 0.0,
                huellkurve: true,
            },
        }
    }

    /// Vorausschau der Transientenstufe in ms beim Stand `regler_ms` des Lookahead-Reglers
    pub fn lookahead_ms(&self, regler_ms: f64) -> f64 {
        (self.la_fest_ms + self.la_faktor * regler_ms).clamp(0.0, super::LOOKAHEAD_MAX_MS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jeder_stil_hat_ein_gueltiges_profil() {
        for stil in LimiterStil::ALLE {
            let p = StilProfil::von(stil);
            assert!(p.huell.folger.iter().any(|f| f.anteil > 0.0), "{stil:?}: kein Folger");
            for f in &p.huell.folger {
                assert!(f.anteil >= 0.0 && f.anteil <= 1.5, "{stil:?}");
                for k in [f.an, f.ab, f.halt] {
                    assert!(k.iter().all(|v| v.is_finite() && *v >= 0.0), "{stil:?}: {k:?}");
                }
            }
            assert!((0.0..1.0).contains(&p.huell.mangel) && p.huell.mangel_ms > 0.0);
            for regler in [0.0, 0.18, 1.5, 5.0] {
                let la = p.lookahead_ms(regler);
                assert!((0.0..=5.0).contains(&la), "{stil:?}: Lookahead {la}");
            }
        }
        // die Stile mit Hüllkurven-Detektor sind die klirrarmen
        for stil in LimiterStil::ALLE {
            assert_eq!(StilProfil::von(stil).huellkurve, stil.klirrarm(), "{stil:?}");
        }
    }
}
