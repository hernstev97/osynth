//! Gleitende Fenster für Regelgrößen: Rechteck-Mittel und das doppelte Rechteck (Dreieck), das
//! aus einem Sprung eine weiche S-Kurve macht.
//!
//! Gebraucht vom Limiter für die Vorausschau: Ein gleitendes Maximum hält die Anforderung über
//! das Fenster fest, das Mittel dahinter fährt die Verstärkung weich dorthin. Weil alle Gewichte
//! nicht negativ sind und sich zu 1 summieren, liegt das Mittel nie unter dem kleinsten und nie
//! über dem größten Wert im Fenster. Hält das Maximum die Anforderung mindestens so lange fest,
//! wie das Fenster lang ist, bleibt das Ergebnis deshalb auf der sicheren Seite (Beweis in
//! `limiter::tests`).
//!
//! ## Echtzeit
//! Reserviert beim Anlegen für das größte Fenster, danach nicht mehr. Die laufende Summe wird
//! einmal je Umlauf des Rings genau nachgerechnet; so sammelt sich kein Rundungsfehler an.

/// Gleitendes Mittel über die letzten `fenster` Werte (Rechteckfenster).
///
/// Ein zweiter, subtraktionsfreier Akkumulator (`neu_summe`) sammelt alle `fenster` Samples die
/// exakte Summe neu ein: streng O(1) je Sample ohne periodische O(L)-Neusummierung und ohne
/// Rundungsdrift.
#[derive(Clone, Debug)]
pub struct Rechteck {
    ring: Box<[f64]>,
    maske: usize,
    pos: usize,
    summe: f64,
    neu_summe: f64,
    neu_zaehler: usize,
    fenster: usize,
    inv_fenster: f64,
}

impl Rechteck {
    /// `max_fenster`: größte Fensterlänge, die je eingestellt wird
    pub fn neu(max_fenster: usize) -> Rechteck {
        let cap = (max_fenster.max(1) + 1).next_power_of_two();
        Rechteck {
            ring: vec![0.0; cap].into_boxed_slice(),
            maske: cap - 1,
            pos: 0,
            summe: 0.0,
            neu_summe: 0.0,
            neu_zaehler: 0,
            fenster: 1,
            inv_fenster: 1.0,
        }
    }

    /// Fensterlänge in Samples (1 = kein Mitteln). Kostet einmal `fenster` Additionen.
    pub fn fenster(&mut self, samples: usize) {
        let w = samples.clamp(1, self.ring.len() - 1);
        if w != self.fenster {
            self.fenster = w;
            self.inv_fenster = 1.0 / w as f64;
            self.nachrechnen();
        }
    }

    pub fn fenster_laenge(&self) -> usize {
        self.fenster
    }

    /// Summe der letzten `fenster` Werte genau neu bilden (nur beim Fensterwechsel).
    fn nachrechnen(&mut self) {
        let maske = self.maske;
        let mut s = 0.0;
        let mut k = self.pos;
        for _ in 0..self.fenster {
            k = k.wrapping_sub(1) & maske;
            s += self.ring[k];
        }
        self.summe = s;
        self.neu_summe = 0.0;
        self.neu_zaehler = 0;
    }

    #[inline(always)]
    pub fn schritt(&mut self, x: f64) -> f64 {
        let maske = self.maske;
        let raus = self.pos.wrapping_sub(self.fenster) & maske;
        self.summe += x - self.ring[raus];
        self.ring[self.pos] = x;
        self.pos = (self.pos + 1) & maske;
        self.neu_summe += x;
        self.neu_zaehler += 1;
        if self.neu_zaehler >= self.fenster {
            self.summe = self.neu_summe;
            self.neu_summe = 0.0;
            self.neu_zaehler = 0;
        }
        self.summe * self.inv_fenster
    }

    /// Ring mit `wert` füllen (Ruhezustand: das Mittel ist dann `wert`).
    pub fn fuellen(&mut self, wert: f64) {
        self.ring.fill(wert);
        self.summe = wert * self.fenster as f64;
        self.neu_summe = 0.0;
        self.neu_zaehler = 0;
    }
}

/// Stereo-gepaartes Rechteckfenster (`[L, R]` in einem Zweierpotenz-Ring: halbiert Index- &
/// Cache-Last und vektorisiert L/R in SSE2).
#[derive(Clone, Debug)]
pub struct RechteckStereo {
    ring: Box<[[f64; 2]]>,
    maske: usize,
    pos: usize,
    summe: [f64; 2],
    neu_summe: [f64; 2],
    neu_zaehler: usize,
    fenster: usize,
    inv_fenster: f64,
}

impl RechteckStereo {
    pub fn neu(max_fenster: usize) -> RechteckStereo {
        let cap = (max_fenster.max(1) + 1).next_power_of_two();
        RechteckStereo {
            ring: vec![[0.0; 2]; cap].into_boxed_slice(),
            maske: cap - 1,
            pos: 0,
            summe: [0.0; 2],
            neu_summe: [0.0; 2],
            neu_zaehler: 0,
            fenster: 1,
            inv_fenster: 1.0,
        }
    }

    pub fn fenster(&mut self, samples: usize) {
        let w = samples.clamp(1, self.ring.len() - 1);
        if w != self.fenster {
            self.fenster = w;
            self.inv_fenster = 1.0 / w as f64;
            let maske = self.maske;
            let mut s = [0.0; 2];
            let mut k = self.pos;
            for _ in 0..self.fenster {
                k = k.wrapping_sub(1) & maske;
                let v = self.ring[k];
                s[0] += v[0];
                s[1] += v[1];
            }
            self.summe = s;
            self.neu_summe = [0.0; 2];
            self.neu_zaehler = 0;
        }
    }

    pub fn fenster_laenge(&self) -> usize {
        self.fenster
    }

    #[inline(always)]
    pub fn schritt(&mut self, x: [f64; 2]) -> [f64; 2] {
        let maske = self.maske;
        let raus = self.pos.wrapping_sub(self.fenster) & maske;
        let alt = self.ring[raus];
        self.summe[0] += x[0] - alt[0];
        self.summe[1] += x[1] - alt[1];
        self.ring[self.pos] = x;
        self.pos = (self.pos + 1) & maske;
        self.neu_summe[0] += x[0];
        self.neu_summe[1] += x[1];
        self.neu_zaehler += 1;
        if self.neu_zaehler >= self.fenster {
            self.summe = self.neu_summe;
            self.neu_summe = [0.0; 2];
            self.neu_zaehler = 0;
        }
        [self.summe[0] * self.inv_fenster, self.summe[1] * self.inv_fenster]
    }

    pub fn fuellen(&mut self, wert: [f64; 2]) {
        self.ring.fill(wert);
        self.summe = [wert[0] * self.fenster as f64, wert[1] * self.fenster as f64];
        self.neu_summe = [0.0; 2];
        self.neu_zaehler = 0;
    }
}

/// Stereo-gepaartes Dreieckfenster (zwei [`RechteckStereo`] hintereinander).
#[derive(Clone, Debug)]
pub struct DreieckStereo {
    a: RechteckStereo,
    b: RechteckStereo,
}

impl DreieckStereo {
    pub fn neu(max_spanne: usize) -> DreieckStereo {
        DreieckStereo { a: RechteckStereo::neu(max_spanne / 2 + 2), b: RechteckStereo::neu(max_spanne / 2 + 2) }
    }

    pub fn spanne(&mut self, samples: usize) {
        let erste = (samples + 2) / 2;
        self.a.fenster(erste);
        self.b.fenster(samples + 2 - erste);
    }

    pub fn spanne_laenge(&self) -> usize {
        self.a.fenster_laenge() + self.b.fenster_laenge() - 2
    }

    #[inline(always)]
    pub fn schritt(&mut self, x: [f64; 2]) -> [f64; 2] {
        let y = self.a.schritt(x);
        self.b.schritt(y)
    }

    pub fn fuellen(&mut self, wert: [f64; 2]) {
        self.a.fuellen(wert);
        self.b.fuellen(wert);
    }
}

/// Zwei Rechtecke hintereinander: Dreieckfenster über zusammen `spanne + 1` Werte. Ein Sprung
/// am Eingang wird zu einer S-Kurve aus zwei Parabelstücken, die genau `spanne` Samples dauert.
#[derive(Clone, Debug)]
pub struct Dreieck {
    a: Rechteck,
    b: Rechteck,
}

impl Dreieck {
    /// `max_spanne`: größte Dauer der S-Kurve in Samples
    pub fn neu(max_spanne: usize) -> Dreieck {
        Dreieck { a: Rechteck::neu(max_spanne / 2 + 2), b: Rechteck::neu(max_spanne / 2 + 2) }
    }

    /// Dauer der S-Kurve in Samples (0 = durchreichen). Die beiden Rechtecke haben zusammen
    /// die Länge `spanne + 2`, das gefaltete Fenster also `spanne + 1` Werte.
    pub fn spanne(&mut self, samples: usize) {
        let erste = (samples + 2) / 2;
        self.a.fenster(erste);
        self.b.fenster(samples + 2 - erste);
    }

    /// eingestellte Dauer der S-Kurve
    pub fn spanne_laenge(&self) -> usize {
        self.a.fenster_laenge() + self.b.fenster_laenge() - 2
    }

    #[inline]
    pub fn schritt(&mut self, x: f64) -> f64 {
        let y = self.a.schritt(x);
        self.b.schritt(y)
    }

    pub fn fuellen(&mut self, wert: f64) {
        self.a.fuellen(wert);
        self.b.fuellen(wert);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rechteck_gegen_einfaches_nachrechnen_und_ohne_drift() {
        let mut zustand = 7u64;
        let mut zufall = move || {
            zustand = zustand.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (zustand >> 40) as f64 / (1u64 << 24) as f64
        };
        let x: Vec<f64> = (0..40_000).map(|_| zufall()).collect();
        for fenster in [1usize, 2, 9, 240] {
            let mut r = Rechteck::neu(240);
            r.fenster(fenster);
            for i in 0..x.len() {
                let y = r.schritt(x[i]);
                if i >= fenster {
                    let soll = x[i + 1 - fenster..=i].iter().sum::<f64>() / fenster as f64;
                    assert!((y - soll).abs() < 1e-12, "Fenster {fenster}, Sample {i}: {y} statt {soll}");
                }
            }
        }
        // Fenster im Betrieb ändern: sofort das Mittel über das neue Fenster
        let mut r = Rechteck::neu(64);
        r.fenster(64);
        for v in &x[..500] {
            r.schritt(*v);
        }
        r.fenster(5);
        let y = r.schritt(x[500]);
        assert!((y - x[496..=500].iter().sum::<f64>() / 5.0).abs() < 1e-12);
    }

    #[test]
    fn dreieck_macht_aus_einem_sprung_eine_s_kurve_der_eingestellten_dauer() {
        for spanne in [0usize, 1, 8, 9, 240] {
            let mut d = Dreieck::neu(240);
            d.spanne(spanne);
            assert_eq!(d.spanne_laenge(), spanne);
            for _ in 0..600 {
                d.schritt(0.0);
            }
            let y: Vec<f64> = (0..600).map(|_| d.schritt(1.0)).collect();
            // monoton, beginnt über 0, ist nach `spanne` Schritten genau am Ziel und bleibt dort
            assert!(y.windows(2).all(|w| w[1] >= w[0] - 1e-15));
            assert!(y[0] > 0.0);
            assert!((y[spanne] - 1.0).abs() < 1e-12, "Spanne {spanne}: nach {spanne} Schritten {}", y[spanne]);
            if spanne > 0 {
                assert!(y[spanne - 1] < 1.0 - 1e-9, "Spanne {spanne}: zu früh am Ziel");
            }
            // in der Mitte bei etwa der Hälfte
            if spanne >= 8 {
                assert!((y[spanne / 2] - 0.5).abs() < 0.15, "Spanne {spanne}: Mitte {}", y[spanne / 2]);
            }
        }
    }

    #[test]
    fn fuellen_setzt_den_ruhewert() {
        let mut d = Dreieck::neu(100);
        d.spanne(40);
        d.fuellen(1.0);
        for _ in 0..200 {
            assert!((d.schritt(1.0) - 1.0).abs() < 1e-12);
        }
    }
}
