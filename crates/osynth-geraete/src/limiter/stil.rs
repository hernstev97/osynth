//! Die acht Stile des Limiters als Daten: Einstellung der Hüllstufe und der Transientenstufe.
//!
//! Die Zahlen sind an den Messungen des Vorbilds ausgeglichen (Paket L,
//! `docs/messungen/messplatz/l-limiter/bericht.md`). Ziele (M) sind je Stil
//! * die Pegelminderung nach Überschreitungen von 1 ms bis 3 s (Träger 6 kHz) bei mehreren
//!   Stellungen von Attack, Release und Lookahead, und
//! * bei den vier klassischen Stilen der Stand der langsamen Stufe **während** der Begrenzung,
//!   abgelesen an den Nulldurchgängen von Tönen bei 50, 100 und 200 Hz.
//!
//! Das Modell (A) ist die Hüllstufe aus [`super::huellstufe`]. Die Suche macht das Beispiel
//! `limiter_ausgleich` mit der echten Hüllstufe; die Ziele stehen in
//! `docs/messungen/messplatz/l-limiter/referenz/ausgleich.txt`.
//!
//! Eigenheiten, die am Vorbild gemessen und hier als Daten gesetzt sind:
//! * Transparent und Druckvoll: Bei langem Attack arbeitet die langsame Stufe nicht
//!   (`attack_aus_ms`).
//! * Druckvoll: Nachbetonung ([`super::nachbetonung`]).
//! * Laut: Der Hauptfolger lädt in S-Form (`zweipolig`): nach 10 ms fast nichts, nach 100 ms
//!   fast alles.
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
                huell: HuellProfil { folger: [f(1.0, [0.01068, 3.209, 1.437], [29.8, 0.1478, 1.065], [2.296, 0.0, 1.0], 0.0164), f(0.9666, [3.788, 0.05227, 1.252], [19.31, 0.02744, 1.255], [0.0, 0.001564, 1.0], 0.00071), f(0.7816, [3.965, 0.01524, 1.439], [12.53, 0.6351, 0.9092], [1.863, 0.02872, 1.0], 0.000579)], mangel: 0.08669, mangel_ms: 117.8, mittelt: false, attack_aus_ms: 650.0 },
                la_fest_ms: 0.0,
                la_faktor: 1.0,
                huellkurve: false,
                halten_min_ms: 0.0,
                trans_halten_ms: 0.0,
                nachbetonung: 0.0,
            },
            LimiterStil::Wuchtig => StilProfil {
                huell: HuellProfil { folger: [f(1.0, [0.8814, 0.05351, 0.9068], [6.067, 0.008666, 0.9681], [0.0, 0.001772, 1.0], 0.00095), f(0.9966, [1.471, 0.4371, 0.8269], [26.34, 5.904, 0.4407], [0.000323, 0.005236, 1.0], 0.01801), f(1.0, [39.88, 0.1053, 1.131], [14.72, 1.294, 0.9226], [1.715, 0.000269, 1.0], 0.0)], mangel: 0.2521, mangel_ms: 0.001541, mittelt: false, attack_aus_ms: 0.0 },
                la_fest_ms: 0.0,
                la_faktor: 1.0,
                huellkurve: false,
                halten_min_ms: 0.35,
                trans_halten_ms: 0.0,
                nachbetonung: 0.0,
            },
            LimiterStil::Druckvoll => StilProfil {
                huell: HuellProfil { folger: [f(0.8991, [0.0, 0.004021, 1.5], [19.09, 0.0557, 1.066], [0.003492, 0.009731, 1.0], 0.0133), f(0.03037, [6.074, 0.000592, 1.414], [19.5, 0.007926, 0.5216], [0.0, 0.0, 1.0], 0.0), f(0.4306, [0.0, 0.2605, 0.7548], [41.57, 0.0589, 1.092], [0.0, 0.119, 1.0], 0.000204)], mangel: 0.3743, mangel_ms: 105.3, mittelt: false, attack_aus_ms: 650.0 },
                la_fest_ms: 0.0,
                la_faktor: 1.0,
                huellkurve: false,
                halten_min_ms: 0.0,
                trans_halten_ms: 0.0,
                nachbetonung: 1.0,
            },
            LimiterStil::Ausgewogen => StilProfil {
                huell: HuellProfil { folger: [f(0.9778, [2.388, 0.2501, 1.144], [0.0186, 9.216, 0.5634], [1.436, 0.4165, 1.0], 607.7), f(0.5057, [0.00043, 0.003433, 1.493], [3.381, 20.62, 0.3], [0.004213, 0.0, 1.0], 0.000185), f(0.03547, [1.315, 0.1475, 0.5366], [0.6284, 0.2048, 1.254], [0.0, 0.001543, 1.0], 0.002789)], mangel: 0.0, mangel_ms: 10.9, mittelt: false, attack_aus_ms: 0.0 },
                la_fest_ms: 0.0,
                la_faktor: 1.0,
                huellkurve: false,
                halten_min_ms: 0.6,
                trans_halten_ms: 0.0,
                nachbetonung: 0.0,
            },
            LimiterStil::Laut => StilProfil {
                huell: HuellProfil { folger: [f(1.0, [3.925, 0.01578, 1.3], [0.3541, 13.4, 0.479], [48.91, 0.08126, 1.0], 9.263).zweipolig(), f(0.0491, [4.742, 0.03837, 1.026], [37.12, 0.01471, 1.344], [0.0, 0.0, 1.0], 0.0), f(0.1251, [0.00301, 0.6016, 0.4868], [0.06512, 9.777, 0.567], [0.0, 0.0, 1.0], 0.000602)], mangel: 0.09363, mangel_ms: 0.001619, mittelt: false, attack_aus_ms: 0.0 },
                la_fest_ms: 0.0,
                la_faktor: 1.0,
                huellkurve: true,
                halten_min_ms: 0.0,
                trans_halten_ms: 1.2,
                nachbetonung: 0.0,
            },
            LimiterStil::Klar => StilProfil {
                huell: HuellProfil { folger: [f(0.9963, [1.544, 0.1246, 1.0], [12.77, 0.1917, 0.9963], [17.24, 0.0, 1.0], 0.0), f(1.0, [94.87, 0.003026, 1.402], [214.0, 0.3883, 1.012], [24.09, 0.001067, 1.0], 0.0), f(0.07676, [6.016, 0.001742, 1.022], [8.0, 0.01, 1.0], [0.0, 0.0, 1.0], 0.0)], mangel: 0.0, mangel_ms: 14.66, mittelt: false, attack_aus_ms: 0.0 },
                la_fest_ms: 0.5,
                la_faktor: 0.0,
                huellkurve: true,
                halten_min_ms: 0.0,
                trans_halten_ms: 1.2,
                nachbetonung: 0.0,
            },
            LimiterStil::Gruppe => StilProfil {
                huell: HuellProfil { folger: [f(1.0, [35.38, 0.04045, 1.226], [10.69, 0.206, 1.153], [0.000344, 0.05766, 1.0], 0.004076), f(1.0, [0.0, 0.04693, 1.014], [0.004657, 0.04084, 1.286], [0.0, 0.005415, 1.0], 0.0), f(0.3469, [0.0, 0.000588, 1.428], [36.18, 0.03973, 1.3], [0.0, 0.0, 1.0], 0.0)], mangel: 0.6, mangel_ms: 31.43, mittelt: false, attack_aus_ms: 0.0 },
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
