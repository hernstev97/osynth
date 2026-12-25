//! Nachbetonung: hebt die Verstärkung kurz an, gleich nachdem die Transientenstufe eine Spitze
//! losgelassen hat. Nur im Stil Druckvoll.
//!
//! ## Was am Vorbild gemessen ist (M, Paket L, `bericht.md` Abschnitt „Zweiter Schritt“)
//! Der Stil Dynamic lässt nach einer Überschreitung die Verstärkung nicht einfach zurückkehren:
//! Sie liegt etwa 7 ms lang **über** dem Ruhewert und fällt dann in 4 ms zurück. Bei Attack 2 s
//! (die langsame Stufe arbeitet dort nicht) sind es nach 10 dB Überschreitung 4,1 bis 4,5 dB,
//! gleich ob die Überschreitung 10 ms oder 1 s dauerte; bei Attack 275 ms etwa 0,6 dB, bei
//! Attack 20 ms nichts Sichtbares. Vor der Überschreitung geschieht nichts.
//!
//! ## Rechenweg (A: eigenes Modell zu diesen Zahlen)
//! `r` ist der Teil der Pegelminderung, den nur die Transientenstufe trägt (Anforderung minus
//! Stand der Hüllstufe, dB ≥ 0). `R` ist `r`, 6,5 ms gehalten und über 4,5 ms gemittelt. Die
//! Anhebung ist `k · max(0, R − r)`: null, solange die Transientenstufe arbeitet; danach `k`
//! mal so viel, wie sie eben noch wegnahm, 6,5 ms lang, dann in 4,5 ms auf null.
//!
//! `k` wächst mit dem Attack-Regler ([`staerke`]): 0,43 bei 2 s, 0,10 bei 275 ms.
//!
//! Die Anhebung wirkt auf das Signal **vor** dem Limiter. Was dadurch über dem Deckel läge,
//! begrenzt er wie alles andere; der Deckel bleibt garantiert.
//!
//! ## Echtzeit
//! Kein Speicher nach dem Anlegen.
use crate::bausteine::fenster::Rechteck;
use crate::bausteine::huellkurve::GleitMaximum;

/// So lange bleibt die Anhebung nach dem Ende einer Spitze stehen, in Sekunden (M)
pub const HALTEN_S: f64 = 0.0065;
/// In dieser Zeit fällt sie danach auf null, in Sekunden (M)
pub const RAMPE_S: f64 = 0.0045;
/// Stärke bei Attack 2 s: Anhebung in dB je dB, die die Transientenstufe allein trug (M: 4,3 dB
/// nach 10 dB)
pub const STAERKE_2S: f64 = 0.43;
/// Exponent des Wachstums mit dem Attack-Regler (M: 0,6 dB von 7,5 dB bei 275 ms)
pub const STAERKE_HOCH: f64 = 0.75;
/// Obergrenze der Stärke (A: über 2 s Attack hinaus ist nichts gemessen)
pub const STAERKE_MAX: f64 = 0.5;

/// Stärke `k` beim Stand `attack_ms` des Attack-Reglers. `grund` skaliert sie je Stil (1 = wie
/// gemessen, 0 = keine Nachbetonung).
pub fn staerke(grund: f64, attack_ms: f64) -> f64 {
    if grund <= 0.0 {
        return 0.0;
    }
    (grund * STAERKE_2S * (attack_ms.max(0.0) / 2000.0).powf(STAERKE_HOCH)).min(STAERKE_MAX)
}

/// Nachbetonung für zwei Kanäle. Siehe die Doku des Moduls.
pub struct Nachbetonung {
    halten: [GleitMaximum; 2],
    glatt: [Rechteck; 2],
    k: f64,
    aktiv_rest: [usize; 2],
    aktiv_voll: usize,
}

impl Nachbetonung {
    pub fn neu(abtastrate: f64) -> Nachbetonung {
        let fs = abtastrate.max(1000.0);
        let halten = ((HALTEN_S * fs).round() as usize).max(1);
        let rampe = ((RAMPE_S * fs).round() as usize).max(1);
        let mut n = Nachbetonung {
            halten: [GleitMaximum::neu(halten), GleitMaximum::neu(halten)],
            glatt: [Rechteck::neu(rampe), Rechteck::neu(rampe)],
            k: 0.0,
            aktiv_rest: [0; 2],
            aktiv_voll: halten + rampe + 8,
        };
        for k in 0..2 {
            n.halten[k].fenster(halten);
            n.glatt[k].fenster(rampe);
        }
        n
    }

    /// Stärke setzen ([`staerke`]); 0 schaltet ab.
    pub fn einstellen(&mut self, k: f64) {
        self.k = k.max(0.0);
    }

    pub fn aktiv(&self) -> bool {
        self.k > 0.0
    }

    #[inline]
    pub fn ruht(&self) -> bool {
        self.aktiv_rest[0] == 0 && self.aktiv_rest[1] == 0
    }

    /// Ein Sample für Kanal `kanal`: `r_db` ist, was die Transientenstufe gerade allein trägt
    /// (dB ≥ 0). Liefert die Anhebung in dB (≥ 0).
    #[inline]
    pub fn schritt(&mut self, kanal: usize, r_db: f64) -> f64 {
        let r = r_db.max(0.0);
        if r > 0.0 {
            self.aktiv_rest[kanal] = self.aktiv_voll;
        } else if self.aktiv_rest[kanal] == 0 {
            return 0.0;
        } else {
            self.aktiv_rest[kanal] -= 1;
        }
        let gehalten = self.glatt[kanal].schritt(self.halten[kanal].schritt(r));
        if self.aktiv_rest[kanal] == 0 {
            self.halten[kanal].zuruecksetzen();
            self.glatt[kanal].fuellen(0.0);
        }
        (self.k * (gehalten - r)).max(0.0)
    }

    pub fn zuruecksetzen(&mut self) {
        for k in 0..2 {
            self.halten[k].zuruecksetzen();
            self.glatt[k].fuellen(0.0);
        }
        self.aktiv_rest = [0; 2];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: f64 = 48_000.0;

    #[test]
    fn staerke_wie_gemessen() {
        assert!((staerke(1.0, 2000.0) - 0.43).abs() < 1e-12);
        // 275 ms: 0,6 dB von 7,5 dB sind 0,08; das Modell liegt bei 0,10
        assert!((staerke(1.0, 275.0) - 0.097).abs() < 0.002);
        assert!(staerke(1.0, 20.0) < 0.015 && staerke(1.0, 0.0) == 0.0);
        assert_eq!(staerke(1.0, 10_000.0), STAERKE_MAX);
        assert_eq!(staerke(0.0, 2000.0), 0.0);
    }

    #[test]
    fn hebt_erst_nach_der_spitze_und_wie_gemessen() {
        // Attack 2 s: 10 dB trägt die Transientenstufe allein, 10 ms lang
        let mut n = Nachbetonung::neu(FS);
        n.einstellen(staerke(1.0, 2000.0));
        let mut verlauf = Vec::new();
        for i in 0..4800 {
            let r = if (480..960).contains(&i) { 10.0 } else { 0.0 };
            verlauf.push(n.schritt(0, r));
        }
        let ms = |t: f64| verlauf[960 + (t * 48.0) as usize];
        // vor und während der Spitze nichts
        assert!(verlauf[..960].iter().all(|v| *v == 0.0));
        // danach 4,3 dB bis 6,5 ms, bei 10 ms noch ein Rest, nach 11 ms nichts mehr
        assert!((ms(0.5) - 4.3).abs() < 0.01 && (ms(5.0) - 4.3).abs() < 0.01, "{} {}", ms(0.5), ms(5.0));
        assert!((ms(10.0) - 0.9).abs() < 0.3, "bei 10 ms: {} (Vorbild 0,7 bis 0,95)", ms(10.0));
        assert!(ms(11.5) == 0.0);
        // der andere Kanal ist unberührt
        assert_eq!(n.schritt(1, 0.0), 0.0);
        // abgeschaltet: nichts
        let mut aus = Nachbetonung::neu(FS);
        assert!(!aus.aktiv());
        assert_eq!((0..2000).map(|i| aus.schritt(0, if i < 500 { 10.0 } else { 0.0 })).fold(0.0, f64::max), 0.0);
    }
}
