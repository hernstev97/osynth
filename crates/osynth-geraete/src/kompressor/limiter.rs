//! Der eingebaute Limiter: ohne Latenz, hält Sample-Spitzen sicher unter der Schwelle.
//!
//! ## Rechenweg
//! Feed-forward in der Log-Domäne: Aus dem Spitzenwert beider Kanäle folgt die nötige
//! Pegelminderung (Ratio ∞:1 mit einem weichen Knie von [`KNIE_DB`] um die Schwelle: Die
//! Begrenzung setzt eine halbe Kniebreite unter der Schwelle sanft ein, die Schwelle selbst
//! ist die Decke). Die Minderung steigt **sofort** (Attack 0),
//! wird [`HALTEN_S`] gehalten und löst dann programmabhängig (schnell nach einzelnen Spitzen,
//! langsam nach anhaltendem Begrenzen). Beide Kanäle bekommen dieselbe Minderung.
//!
//! Weil die Minderung in jedem Sample mindestens so groß ist wie nötig, gilt für jedes Sample
//! `|Ausgang| <= Schwelle` (im Test geprüft). Unterhalb des Knies ist der Faktor genau 1.
//!
//! ## Grenze dessen, was ohne Vorausschau geht
//! * **Keine True-Peak-Garantie.** Der Detektor schätzt zwar auch die Spitzen zwischen den
//!   Samples (4-fach überabgetastet, ohne Latenz) und hält damit anhaltende hohe Töne an der
//!   Decke. Bei einem Einsatz kommt diese Schätzung aber etwa 2 Samples zu spät; zwischen den
//!   Samples kann das rekonstruierte Signal dann über der Schwelle liegen (bei Rauschen mehrere
//!   dB). Eine garantierte True-Peak-Decke braucht Vorausschau, also Latenz.
//! * **Der Attack ist ein Sprung.** Ohne Vorausschau kann der Faktor nicht vorab sinken. Bei
//!   einer Spitze, die die Schwelle deutlich übersteigt, fällt er von einem Sample zum
//!   nächsten; das ist kurzzeitig Verzerrung (und etwas Aliasing). Das weiche Knie und die
//!   Haltezeit mildern das, sie beseitigen es nicht.
//! * Für lautes Mastering gehört ein Limiter mit Vorausschau dahinter (späteres Gerät).
//!
//! Zeiten und Kniebreite sind **Annahmen** (für den Limiter des Vorbilds ist nur belegt, dass
//! er bei allen Typen gleich ist, nicht auf „Release automatisch“ reagiert und seine Schwelle
//! bis −10 dB reicht).
use super::kennlinie::Kennlinie;
use crate::bausteine::huellkurve::{GleitMaximum, Verknuepfung, WahreSpitze, ZweiStufen, ZweiStufenZeit, db, koeff, linear};

/// Breite des Knies in dB (die Begrenzung setzt die Hälfte davon unter der Schwelle sanft ein)
pub const KNIE_DB: f64 = 2.0;
/// Haltezeit nach einer Spitze, bevor das Release beginnt (deckt Halbwellen bis 50 Hz)
pub const HALTEN_S: f64 = 0.010;
/// Release nach einer einzelnen Spitze
pub const RELEASE_SCHNELL_S: f64 = 0.040;
/// Release nach anhaltendem Begrenzen
pub const RELEASE_LANGSAM_S: f64 = 0.250;
/// So lange muss begrenzt werden, bis das langsame Release greift
pub const UEBERGANG_S: f64 = 0.150;

#[derive(Clone, Debug)]
pub struct Limiter {
    stufen: ZweiStufen,
    zeit: ZweiStufenZeit,
    /// gehaltene Pegelminderung in dB
    gehalten: f64,
    haltezeit: GleitMaximum,
    detektor: WahreSpitze,
}

impl Limiter {
    pub fn neu(abtastrate: f64) -> Limiter {
        let fenster = (HALTEN_S * abtastrate).round() as usize;
        let mut haltezeit = GleitMaximum::neu(fenster);
        haltezeit.fenster(fenster);
        Limiter {
            stufen: ZweiStufen::default(),
            zeit: ZweiStufenZeit {
                attack: 0.0,
                release_schnell: koeff(RELEASE_SCHNELL_S, abtastrate),
                uebergang: koeff(UEBERGANG_S, abtastrate),
                release_langsam: koeff(RELEASE_LANGSAM_S, abtastrate),
                anteil: 1.0,
            },
            gehalten: 0.0,
            haltezeit,
            detektor: WahreSpitze::neu(),
        }
    }

    /// Ein Stereo-Sample begrenzen. `schwelle_db` ist die Decke in dBFS. Liefert den Faktor
    /// (≤ 1) und die Pegelminderung in dB.
    #[inline]
    pub fn schritt(&mut self, l: f64, r: f64, schwelle_db: f64) -> (f64, f64) {
        // Spitzenwert samt der Spitzen zwischen den Samples; nie kleiner als der Betrag des
        // aktuellen Samples, darum gilt die Decke für jedes Sample
        let spitze = self.detektor.schritt(l, r, Verknuepfung::Max);
        // Ratio ∞:1 mit Knie um die Schwelle: Der Ausgang nähert sich der Schwelle von unten
        // und erreicht sie eine halbe Kniebreite darüber; höher kommt er nie.
        let k = Kennlinie { schwelle: schwelle_db, steigung: 1.0, knie: KNIE_DB, grenze: f64::MAX, weich: 0.0 };
        let noetig = if spitze > 0.0 { k.roh(db(spitze)) } else { 0.0 };
        if noetig <= 0.0 && self.gehalten == 0.0 && self.stufen.wert() == 0.0 {
            // nichts zu tun: das gleitende Maximum trotzdem weiterführen
            self.haltezeit.schritt(0.0);
            return (1.0, 0.0);
        }
        // Haltezeit: gleitendes Maximum der nötigen Minderung
        self.gehalten = self.haltezeit.schritt(noetig);
        let gr = self.stufen.schritt(self.gehalten, &self.zeit);
        // unter einem Millionstel dB gilt der Faktor als genau 1 (der Sprung liegt bei −139 dB)
        if gr <= 1.0e-6 { (1.0, 0.0) } else { (linear(-gr), gr) }
    }

    pub fn zuruecksetzen(&mut self) {
        self.stufen.zuruecksetzen();
        self.gehalten = 0.0;
        self.haltezeit.zuruecksetzen();
        self.detektor.zuruecksetzen();
    }

    pub fn beruhigen(&mut self) {
        self.detektor.beruhigen();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kein_sample_ueber_der_schwelle_und_darunter_unveraendert() {
        let sr = 48_000.0;
        for schwelle in [0.0, -3.0, -10.0] {
            let mut lim = Limiter::neu(sr);
            let decke = linear(schwelle);
            let mut zustand = 12345u64;
            let mut groesste: f64 = 0.0;
            for n in 0..96_000 {
                // Rauschen mit Ausbrüchen bis +12 dB über der Schwelle, dazu ein tiefer Ton
                zustand = zustand.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let rauschen = ((zustand >> 33) as f64 / (1u64 << 31) as f64) - 1.0;
                let laut = if (n / 4800) % 2 == 0 { 4.0 } else { 0.3 };
                let x = decke * laut * (0.6 * rauschen + 0.4 * (std::f64::consts::TAU * 55.0 * n as f64 / sr).sin());
                let (g, gr) = lim.schritt(x, -0.7 * x, schwelle);
                assert!(g <= 1.0 && gr >= 0.0);
                groesste = groesste.max((x * g).abs());
                assert!((x * g).abs() <= decke * (1.0 + 1e-12), "Sample {n}: {} über {decke}", (x * g).abs());
            }
            assert!(groesste > decke * 0.9, "der Limiter hat gearbeitet: {groesste}");
        }
        // unter dem Knie: Faktor genau 1
        let mut lim = Limiter::neu(sr);
        for n in 0..1000 {
            let x = 0.7 * (n as f64 * 0.1).sin();
            assert_eq!(lim.schritt(x, x, 0.0), (1.0, 0.0));
        }
    }

    #[test]
    fn haelt_und_loest_programmabhaengig() {
        let sr = 48_000.0;
        // einzelne Spitze 6 dB über der Schwelle
        let mut lim = Limiter::neu(sr);
        let (_, gr0) = lim.schritt(2.0, 2.0, 0.0);
        assert!((gr0 - 6.0206).abs() < 1e-3);
        // während der Haltezeit bleibt die Minderung stehen
        let mut gr = 0.0;
        for _ in 0..((HALTEN_S * sr) as usize - 1) {
            gr = lim.schritt(0.0, 0.0, 0.0).1;
        }
        assert!((gr - gr0).abs() < 1e-9, "gehalten: {gr}");
        // danach schnelles Release: nach weiteren 40 ms auf etwa 1/e
        for _ in 0..(RELEASE_SCHNELL_S * sr) as usize {
            gr = lim.schritt(0.0, 0.0, 0.0).1;
        }
        assert!(gr < gr0 * 0.45 && gr > gr0 * 0.25, "nach einer Spitze: {gr}");
        // anhaltendes Begrenzen: das Release dauert deutlich länger
        let mut lim = Limiter::neu(sr);
        for _ in 0..(2.0 * sr) as usize {
            lim.schritt(2.0, 2.0, 0.0);
        }
        for _ in 0..((HALTEN_S + RELEASE_SCHNELL_S) * sr) as usize {
            gr = lim.schritt(0.0, 0.0, 0.0).1;
        }
        assert!(gr > gr0 * 0.7, "nach anhaltendem Begrenzen: {gr}");
        // und kommt wieder genau bei 0 an
        for _ in 0..(5.0 * sr) as usize {
            lim.schritt(0.0, 0.0, 0.0);
        }
        assert_eq!(lim.schritt(0.5, 0.5, 0.0), (1.0, 0.0));
    }
}
