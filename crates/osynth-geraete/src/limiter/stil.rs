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
    /// Die Hüllstufe sieht die Anforderung mindestens so lange gehalten (ms), auch wenn der
    /// Lookahead-Regler kürzer steht. Töne, deren Halbwelle kürzer ist, sind für sie konstant:
    /// Darüber regelt die Transientenstufe nicht mehr jede Halbwelle (M: am Vorbild fällt der
    /// Klirr von Allround ab 1 kHz, von Punchy ab 500 Hz steil ab, bei Transparent erst ab 2 kHz).
    pub halten_min_ms: f64,
    /// Die Transientenstufe hält die Anforderung mindestens so lange (ms), auch wenn ihre
    /// Vorausschau kürzer ist: Sie gibt dann nach einer Spitze erst danach frei und regelt
    /// Schwebungen und Halbwellen, die kürzer sind, nicht einzeln (M: Modern hält nach einer
    /// kurzen Spitze etwa 1 ms und lässt zwei Töne bei 18 und 19 kHz unmoduliert).
    pub trans_halten_ms: f64,
    /// Nachbetonung ([`super::nachbetonung`]): 1 = wie am Vorbild gemessen, 0 = keine
    pub nachbetonung: f64,
}

const fn f(anteil: f64, an: [f64; 3], ab: [f64; 3], halt: [f64; 3], halt_lade_ms: f64) -> Folger {
    Folger { anteil, an, ab, halt, halt_lade_ms, zweipolig: false }
}

impl StilProfil {
    pub fn von(stil: LimiterStil) -> StilProfil {
        match stil {
            LimiterStil::Transparent => StilProfil {
                huell: HuellProfil { folger: [f(1.0, [0.02571, 0.2606, 1.3], [20.12, 0.1574, 1.084], [1.953, 0.000891, 1.0], 0.004854), f(0.4425, [0.003502, 0.01287, 1.425], [32.93, 0.1592, 1.195], [0.0, 0.000244, 1.0], 0.001257), f(0.9483, [4.732, 0.01329, 1.5], [6.183, 1.472, 0.7443], [1.821, 0.00022, 1.0], 0.000451)], mangel: 0.1523, mangel_ms: 179.9, mittelt: false, attack_aus_ms: 650.0 },
                la_fest_ms: 0.0,
                la_faktor: 1.0,
                huellkurve: false,
                halten_min_ms: 0.0,
                trans_halten_ms: 0.0,
                nachbetonung: 0.0,
            },
            LimiterStil::Wuchtig => StilProfil {
                huell: HuellProfil { folger: [f(1.0, [0.1141, 0.03193, 0.994], [5.116, 0.01321, 0.9476], [0.0, 0.000469, 1.0], 0.0), f(1.0, [0.3609, 0.5114, 0.8303], [28.76, 4.934, 0.4739], [0.00089, 0.005212, 1.0], 0.01271), f(1.0, [75.24, 0.03422, 1.268], [0.002085, 1.338, 0.9223], [1.905, 0.0, 1.0], 0.0)], mangel: 0.2596, mangel_ms: 0.001, mittelt: false, attack_aus_ms: 0.0 },
                la_fest_ms: 0.0,
                la_faktor: 1.0,
                huellkurve: false,
                halten_min_ms: 0.35,
                trans_halten_ms: 0.0,
                nachbetonung: 0.0,
            },
            LimiterStil::Druckvoll => StilProfil {
                huell: HuellProfil { folger: [f(0.9184, [0.0, 0.01483, 1.5], [20.4, 0.2383, 0.9106], [0.0, 0.00834, 1.0], 0.001204), f(0.05126, [5.18, 0.000216, 1.394], [15.11, 0.00272, 0.4195], [0.0, 0.002966, 1.0], 0.000738), f(0.4068, [0.0, 0.03306, 0.972], [50.0, 0.01049, 1.33], [0.0001694, 0.03502, 1.0], 0.002208)], mangel: 0.461, mangel_ms: 244.8, mittelt: false, attack_aus_ms: 0.0 },
                la_fest_ms: 0.0,
                la_faktor: 1.0,
                huellkurve: false,
                halten_min_ms: 0.0,
                trans_halten_ms: 0.0,
                nachbetonung: 1.0,
            },
            LimiterStil::Ausgewogen => StilProfil {
                huell: HuellProfil { folger: [f(0.9854, [2.461, 0.3544, 1.079], [0.002433, 9.838, 0.531], [1.817, 0.4202, 1.0], 39.22), f(0.6095, [0.0, 0.004077, 1.5], [3.008, 18.05, 0.3287], [0.2016, 0.0, 1.0], 0.0005648), f(0.08582, [0.889, 0.4218, 0.7586], [0.4067, 0.933, 1.087], [0.0, 0.0009236, 1.0], 0.002482)], mangel: 0.0, mangel_ms: 10.46, mittelt: true, attack_aus_ms: 0.0 },
                la_fest_ms: 0.0,
                la_faktor: 1.0,
                huellkurve: false,
                halten_min_ms: 0.6,
                trans_halten_ms: 0.0,
                nachbetonung: 0.0,
            },
            LimiterStil::Laut => StilProfil {
                huell: HuellProfil { folger: [f(1.0, [6.507, 0.3107, 0.9407], [0.8483, 5.363, 0.5911], [29.35, 0.2413, 1.0], 16.2), f(0.1986, [2.826, 0.01039, 1.217], [33.15, 0.0, 0.805], [0.0, 0.0, 1.0], 0.0002649), f(0.08754, [22.34, 0.007729, 0.3651], [0.04183, 13.96, 0.6244], [0.0002152, 0.03746, 1.0], 0.0004718)], mangel: 0.04267, mangel_ms: 0.003458, mittelt: false, attack_aus_ms: 0.0 },
                la_fest_ms: 0.0,
                la_faktor: 1.0,
                huellkurve: true,
                halten_min_ms: 0.0,
                trans_halten_ms: 1.2,
                nachbetonung: 0.0,
            },
            LimiterStil::Klar => StilProfil {
                huell: HuellProfil { folger: [f(0.961, [0.9185, 0.1263, 1.0], [12.07, 0.1974, 0.9966], [17.11, 0.0, 1.0], 0.0), f(1.0, [105.4, 0.003692, 1.369], [217.0, 0.369, 1.017], [21.15, 0.0, 1.0], 0.0), f(0.07676, [6.016, 0.001742, 1.022], [8.0, 0.01, 1.0], [0.0, 0.0, 1.0], 0.0)], mangel: 0.0, mangel_ms: 14.66, mittelt: false, attack_aus_ms: 0.0 },
                la_fest_ms: 0.5,
                la_faktor: 0.0,
                huellkurve: true,
                halten_min_ms: 0.0,
                trans_halten_ms: 1.2,
                nachbetonung: 0.0,
            },
            LimiterStil::Gruppe => StilProfil {
                huell: HuellProfil { folger: [f(0.9959, [49.83, 0.04931, 1.202], [3.463, 0.5026, 1.014], [0.0, 0.06436, 1.0], 0.001324), f(1.0, [0.0, 0.123, 0.8822], [7.207, 0.0532, 1.237], [0.0, 0.01701, 1.0], 0.0001115), f(0.2055, [0.0826, 0.0, 1.141], [77.66, 0.004088, 1.47], [0.0, 0.0, 1.0], 0.001405)], mangel: 0.5698, mangel_ms: 39.05, mittelt: false, attack_aus_ms: 0.0 },
                la_fest_ms: 0.0,
                la_faktor: 1.0,
                huellkurve: true,
                halten_min_ms: 0.0,
                trans_halten_ms: 1.2,
                nachbetonung: 0.0,
            },
            LimiterStil::Sanft => StilProfil {
                huell: HuellProfil { folger: [f(0.9177, [0.0002223, 0.0265, 0.3], [0.0, 0.00139, 1.5], [0.0, 0.0, 1.0], 0.0006843), f(0.211, [0.8788, 0.0, 0.363], [138.3, 6.378, 0.6767], [0.0, 0.0, 1.0], 0.003451), f(1.0, [108.0, 1.188, 0.5568], [102.8, 1.624, 0.887], [6.697, 0.002291, 1.0], 0.001002)], mangel: 0.05781, mangel_ms: 2672.0, mittelt: false, attack_aus_ms: 0.0 },
                la_fest_ms: 5.0,
                la_faktor: 0.0,
                huellkurve: true,
                halten_min_ms: 0.0,
                trans_halten_ms: 0.0,
                nachbetonung: 0.0,
            },
        }
    }

    /// Die Kopplung der Transienten wirkt in den klirrarmen Stilen nur auf den Teil, den die
    /// Hüllstufe des auslösenden Kanals noch nicht trägt (M: bei Modern geht der gekoppelte
    /// Kanal in einer langen Überschreitung auf 0 dB zurück); in den klassischen Stilen auf die
    /// ganze Anforderung (M: bei Transparent bleibt er die ganze Zeit um 10 dB gedrückt).
    pub fn kopplung_nur_rest(&self) -> bool {
        self.huellkurve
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
