//! Wachstufe: die letzte Stufe des Limiters, die den Deckel am fertigen Signal durchsetzt.
//!
//! Die Hauptstufe begrenzt bei der hohen Rate der Überabtastung. Beim Heruntertasten schwingt
//! das Filter über, und zwischen den Samples kann das Ergebnis höher liegen als an den Samples
//! (das Vorbild beschreibt dasselbe: Was die schnelle Begrenzung an wahren Spitzen erzeugt,
//! wird danach sanft abgesenkt). Die Wachstufe misst deshalb das fertige Signal bei der
//! Basisrate mit [`Zwischenspitze`] und senkt kurz ab, wo es über dem Ziel liegt.
//!
//! ## Rechenweg je Durchgang (B: Vorausschau-Limiter mit gehaltenem Minimum und FIR-Glättung)
//! 1. Spitze `p[n]` des Stücks ab `x[n − 6]` (True Peak: Sample und sieben Punkte dahinter;
//!    Sample-Deckel: nur das Sample). Der erste Durchgang nimmt dazu den langen Detektor
//!    ([`Langspitze`], 64 Stützstellen) und setzt statt 12 überall 64.
//! 2. Nötige Minderung `m[n] = 1 − min(1, ziel / p[n])`.
//! 3. Gleitendes Maximum von `m` über `12 + spanne` Werte, im ersten Durchgang danach ein
//!    Release von 10 ms, dahinter das Dreieckfenster über `spanne + 1` Werte ([`Dreieck`]).
//! 4. Das Ergebnis wirkt auf das Sample, das `11 + spanne` Samples zurückliegt.
//!
//! Damit ist die Verstärkung über alle zwölf Samples, von denen ein zu hoher Punkt abhängt,
//! mindestens so weit abgesenkt, wie dieser Punkt es braucht; bei einer einzelnen Spitze ist
//! sie über diese zwölf Samples sogar **gleich**, der Punkt landet dann genau auf dem Ziel.
//! Wo sich die Verstärkung über die zwölf Samples ändert, bleibt ein Fehler zweiter Ordnung.
//! Den fängt ein zweiter, kürzerer Durchgang ([`Wache`] rechnet zwei hintereinander).
//!
//! ## Was „wahre Spitze“ hier heißt
//! Der Maßstab ist BS.1770-4 Anhang 2: Daran hält die Wachstufe das Ziel in allen Prüfsignalen
//! genau (Test), wie das Vorbild (−1,000 dBTP, gemessen). Ein Messgerät mit längerem Filter
//! liest bei Signalen, die bis zur halben Abtastrate gefüllt sind, mehr als Anhang 2: Zwölf
//! Stützstellen können das nicht sehen. Der erste Durchgang liest deshalb zusätzlich mit 64
//! Stützstellen. Gegen einen 64-Punkte-Sinc bleibt danach ein Rest (Zahlen im Test und im
//! Bericht des Pakets); eine obere Schranke gibt es für solche Folgen bei keinem endlichen
//! Filter.
//!
//! ## Latenz
//! Fest [`Wache::LATENZ`] Samples, in jeder Betriebsart (auch ausgeschaltet: dann nur Verzögerung),
//! damit das Umschalten von True Peak die gemeldete Latenz nicht ändert.
use super::spitzen::{KERN, KERN_LANG, Langspitze, VERZUG, VERZUG_LANG, Zwischenspitze};
use crate::bausteine::fenster::Dreieck;
use crate::bausteine::huellkurve::GleitMaximum;

/// Was die Wachstufe durchsetzt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wachart {
    /// nur verzögern
    Aus,
    /// Samples bleiben unter dem Ziel
    Sample,
    /// auch die Punkte zwischen den Samples bleiben unter dem Ziel
    WahreSpitze,
}

/// O(1)-Oberschranke des laufenden Spitzenbetrags über mindestens die letzten 64 Samples
/// (8 Blöcke à 8 Samples -> echte Obermenge der letzten 64 Samples, Kosten: 1 `max` je Sample).
#[derive(Clone, Copy, Debug, Default)]
struct SpitzenSchranke64 {
    bloecke: [f64; 8],
    block_pos: usize,
    sub_pos: usize,
    aktuell: f64,
    gesamt_alt: f64,
}

impl SpitzenSchranke64 {
    #[inline(always)]
    fn schritt(&mut self, ax: f64) -> f64 {
        self.aktuell = self.aktuell.max(ax);
        let oben = self.gesamt_alt.max(self.aktuell);
        self.sub_pos += 1;
        if self.sub_pos == 8 {
            self.sub_pos = 0;
            self.bloecke[self.block_pos] = self.aktuell;
            self.aktuell = 0.0;
            self.block_pos = (self.block_pos + 1) & 7;
            let mut m = self.bloecke[0];
            for &v in &self.bloecke[1..] {
                m = m.max(v);
            }
            self.gesamt_alt = m;
        }
        oben
    }

    fn zuruecksetzen(&mut self) {
        *self = SpitzenSchranke64::default();
    }
}

/// Ein Durchgang für einen Kanal.
#[derive(Clone, Debug)]
struct Durchgang {
    spitze: Zwischenspitze,
    /// langer Detektor (nur im ersten Durchgang) und die Werte des kurzen, um den Unterschied
    /// der Lage verzögert
    lang: Option<Langspitze>,
    /// Billige exakte Oberschranke der letzten >= 64 Samples für die L1-Wache vor `Langspitze`
    schranke64: SpitzenSchranke64,
    kurz_ring: [f64; VERZUG_LANG - VERZUG],
    kurz_pos: usize,
    halten: GleitMaximum,
    /// gehaltene Minderung mit Release (Pol 0 = ohne)
    huelle: f64,
    release: f64,
    /// kleiner Teil der Minderung (bis `klein`) mit langem Release
    sockel: f64,
    release_sockel: f64,
    /// bis zu dieser Minderung zählt sie zum Sockel (Limiter: [`Wache::KLEIN`])
    klein: f64,
    glatt: Dreieck,
    /// Signal, um `KERN − 1 + spanne` verzögert
    ring: Box<[f64]>,
    pos: usize,
    /// Spitzen, um `KERN − 1 + spanne − VERZUG` verzögert (passend zum Sample am Ausgang)
    ring_p: Box<[f64]>,
    pos_p: usize,
    /// Noch abzuarbeitende Samples nach letztem Nicht-Null-Eingang (Stille-Schnellpfad, bitgenau)
    aktiv_rest: usize,
    aktiv_voll: usize,
}

impl Durchgang {
    /// `release`, `release_sockel`: Pole je Sample (0 = die Minderung endet mit der Haltezeit).
    /// `lang`: zusätzlich den langen Detektor rechnen.
    fn neu(spanne: usize, release: f64, release_sockel: f64, klein: f64, lang: bool) -> Durchgang {
        let (kern, verzug) = if lang { (KERN_LANG, VERZUG_LANG) } else { (KERN, VERZUG) };
        let mut halten = GleitMaximum::neu(kern + spanne);
        halten.fenster(kern + spanne);
        let mut glatt = Dreieck::neu(spanne);
        glatt.spanne(spanne);
        let lang_ring = kern - 1 + spanne;
        let aktiv_voll = 2 * (kern + spanne) + (VERZUG_LANG - VERZUG) + 16;
        Durchgang {
            spitze: Zwischenspitze::neu(),
            lang: lang.then(Langspitze::neu),
            schranke64: SpitzenSchranke64::default(),
            kurz_ring: [0.0; VERZUG_LANG - VERZUG],
            kurz_pos: 0,
            halten,
            huelle: 0.0,
            release,
            sockel: 0.0,
            release_sockel,
            klein,
            glatt,
            ring: vec![0.0; lang_ring].into_boxed_slice(),
            pos: 0,
            ring_p: vec![0.0; lang_ring - verzug].into_boxed_slice(),
            pos_p: 0,
            aktiv_rest: 0,
            aktiv_voll,
        }
    }

    #[inline]
    fn still(&self) -> bool {
        self.aktiv_rest == 0 && self.huelle == 0.0 && self.sockel == 0.0
    }

    /// Liefert das verzögerte, abgesenkte Sample und die Spitze des Stücks ab diesem Sample
    /// nach der Absenkung. `messen`: die wahre Spitze auch dann rechnen, wenn sie nicht
    /// begrenzt wird (für die Anzeige).
    #[inline]
    fn schritt(&mut self, x: f64, art: Wachart, ziel: f64, messen: bool) -> (f64, f64) {
        if x != 0.0 {
            self.aktiv_rest = self.aktiv_voll;
        } else if self.aktiv_rest == 0 && self.huelle == 0.0 && self.sockel == 0.0 {
            return (0.0, 0.0);
        } else if self.aktiv_rest > 0 {
            self.aktiv_rest -= 1;
        }
        let max64 = if self.lang.is_some() { self.schranke64.schritt(x.abs()) } else { f64::INFINITY };
        // (gemeldet wird die Spitze nur aus dem zweiten Durchgang; hier dient sie der Absenkung)
        // Im ersten Durchgang (`!messen`) spart die exakte L1-Schranke `max64 * L1 <= ziel` die
        // teure 12-/64-Tap-Faltung vollständig, weil das FIR garantiert `<= ziel` bleibt!
        let (mut p_anzeige, mut p) = if art == Wachart::WahreSpitze || messen {
            if !messen && max64 * self.spitze.l1_schranke() <= ziel {
                let s = self.spitze.schritt_nur_sample(x);
                (s, s)
            } else {
                let voll = self.spitze.schritt(x);
                (voll, if art == Wachart::WahreSpitze { voll } else { self.spitze.sample().abs() })
            }
        } else {
            let s = self.spitze.schritt_nur_sample(x);
            (s, s)
        };
        if let Some(lang) = self.lang.as_mut() {
            // Der kurze Detektor ist 26 Samples früher dran als der lange: seine Werte warten,
            // bis beide dasselbe Stück beurteilen. Es zählt der größere.
            let alt = self.kurz_ring[self.kurz_pos];
            self.kurz_ring[self.kurz_pos] = p;
            self.kurz_pos += 1;
            if self.kurz_pos == self.kurz_ring.len() {
                self.kurz_pos = 0;
            }
            p = alt;
            if art == Wachart::WahreSpitze && max64 * lang.l1_schranke() > ziel {
                p = p.max(lang.schritt(x));
                p_anzeige = p;
            } else {
                // Sample-Deckel oder garantiert unter `ziel`: nur Ring nachführen (0 MACs!)
                lang.schritt_leer(x);
            }
        }
        let m = if art != Wachart::Aus && p > ziel { 1.0 - ziel / p } else { 0.0 };
        // nach der Haltezeit klingt die Minderung aus, statt abzureißen (nie unter das Gehaltene)
        let gehalten = self.halten.schritt(m);
        self.huelle = gehalten.max(self.huelle * self.release);
        if self.huelle < 1.0e-12 {
            self.huelle = 0.0;
        }
        // Sockel: der kleine Teil der Minderung klingt sehr langsam aus. Eine stehende kleine
        // Absenkung (ein Ton, den Anhang 2 zu hoch liest) wird so zu einer festen Verstärkung
        // statt zu einem Muster im Takt der Schwingung.
        self.sockel = gehalten.min(self.klein).max(self.sockel * self.release_sockel);
        if self.sockel < 1.0e-12 {
            self.sockel = 0.0;
        }
        let g = 1.0 - self.glatt.schritt(self.huelle.max(self.sockel));
        let alt = self.ring[self.pos];
        self.ring[self.pos] = x;
        self.pos += 1;
        if self.pos == self.ring.len() {
            self.pos = 0;
        }
        let p_alt = self.ring_p[self.pos_p];
        self.ring_p[self.pos_p] = p_anzeige;
        self.pos_p += 1;
        if self.pos_p == self.ring_p.len() {
            self.pos_p = 0;
        }
        (alt * g, p_alt * g)
    }

    fn zuruecksetzen(&mut self) {
        self.spitze.zuruecksetzen();
        if let Some(l) = self.lang.as_mut() {
            l.zuruecksetzen();
        }
        self.schranke64.zuruecksetzen();
        self.kurz_ring = [0.0; VERZUG_LANG - VERZUG];
        self.aktiv_rest = 0;
        self.kurz_pos = 0;
        self.halten.zuruecksetzen();
        self.huelle = 0.0;
        self.sockel = 0.0;
        self.glatt.fuellen(0.0);
        self.ring.fill(0.0);
        self.ring_p.fill(0.0);
        self.pos = 0;
        self.pos_p = 0;
    }
}

/// Wachstufe für einen Kanal: zwei Durchgänge hintereinander.
#[derive(Clone, Debug)]
pub struct Wache {
    a: Durchgang,
    b: Durchgang,
}

impl Wache {
    /// Dauer der Absenkung vor einer Spitze im ersten und im zweiten Durchgang, Samples
    const SPANNE_A: usize = 24;
    const SPANNE_B: usize = 12;
    /// Release des ersten Durchgangs in Sekunden. Ohne Release folgte die Absenkung bei einem
    /// Ton jedem einzelnen Überschwinger; weil deren Höhe von der Lage der Samples abhängt,
    /// entstünde ein Muster im Takt der Abtastrate (Aliasing). Mit 10 ms bleibt die Absenkung
    /// über die Schwingung fast konstant (A; gemessen im Test `ueberabtastung_senkt_das_aliasing`).
    pub const RELEASE_S: f64 = 0.010;
    /// Bis zu dieser Minderung (linear; 0,035 sind 0,3 dB) klingt die Absenkung des ersten
    /// Durchgangs mit [`Wache::RELEASE_SOCKEL_S`] aus statt mit [`Wache::RELEASE_S`].
    pub const KLEIN: f64 = 0.035;
    /// Release des Sockels in Sekunden (A). Die Wachstufe gleicht im Dauerbetrieb aus, was
    /// Anhang 2 mehr liest als der Detektor der Hauptstufe: je nach Frequenz 0 bis 0,22 dB.
    /// Mit 0,4 s steht diese Absenkung über die Schwingung auch tiefer Töne still (gemessen:
    /// Klirr eines 100-Hz-Tons in den klirrarmen Stilen unter −100 dB statt −70 dB).
    pub const RELEASE_SOCKEL_S: f64 = 0.4;
    /// Verzögerung der Wachstufe in Samples
    pub const LATENZ: usize = (KERN_LANG - 1) + (KERN - 1) + Self::SPANNE_A + Self::SPANNE_B;

    /// `abtastrate`: für die Release-Zeit des ersten Durchgangs ([`Wache::RELEASE_S`])
    pub fn neu(abtastrate: f64) -> Wache {
        Wache::mit_sockel(abtastrate, Self::KLEIN, Self::RELEASE_SOCKEL_S)
    }

    /// Wie [`Wache::neu`], aber die Minderung klingt bis zur Größe `klein` (linear, 0 … 1) mit
    /// dem langen Release `release_sockel_s` aus. Mit `klein = 1` gilt das für die ganze
    /// Minderung: Die Absenkung steht dann über die Schwingung eines Tons fast still (der
    /// Clipper nutzt das, OSY-108: Seine Überschwinger sind mit rund 1 dB größer als die des
    /// Limiters, und eine Absenkung, die jedem einzelnen folgt, erzeugt Nebenlinien).
    pub fn mit_sockel(abtastrate: f64, klein: f64, release_sockel_s: f64) -> Wache {
        let fs = abtastrate.max(1000.0);
        let release = (-1.0 / (Self::RELEASE_S * fs)).exp();
        let sockel = (-1.0 / (release_sockel_s.max(1.0e-4) * fs)).exp();
        let klein = klein.clamp(0.0, 1.0);
        Wache { a: Durchgang::neu(Self::SPANNE_A, release, sockel, klein, true), b: Durchgang::neu(Self::SPANNE_B, 0.0, 0.0, klein, false) }
    }

    /// Ein Sample. Liefert das Sample, das [`Wache::LATENZ`] zurückliegt, abgesenkt, und die
    /// **wahre** Spitze des Stücks ab diesem Sample am Ausgang (für die Anzeige; sie wird in
    /// jeder Betriebsart gemessen, begrenzt nur bei [`Wachart::WahreSpitze`]).
    #[inline]
    pub fn schritt(&mut self, x: f64, art: Wachart, ziel: f64) -> (f64, f64) {
        let (y, _) = self.a.schritt(x, art, ziel, false);
        self.b.schritt(y, art, ziel, true)
    }

    #[inline]
    pub fn still(&self) -> bool {
        self.a.still() && self.b.still()
    }

    pub fn zuruecksetzen(&mut self) {
        self.a.zuruecksetzen();
        self.b.zuruecksetzen();
    }
}

#[cfg(test)]
mod tests {
    use super::super::spitzen::{wahre_spitze_anhang2, wahre_spitze_genau};
    use super::*;
    use std::f64::consts::TAU;

    fn laufen(x: &[f64], art: Wachart, ziel: f64) -> Vec<f32> {
        let mut w = Wache::neu(48_000.0);
        x.iter().map(|v| w.schritt(*v, art, ziel).0 as f32).collect()
    }

    #[test]
    fn verzoegert_genau_um_die_latenz_und_laesst_leises_unberuehrt() {
        let x: Vec<f64> = (0..2000).map(|n| 0.5 * (TAU * 0.013 * n as f64).sin()).collect();
        for art in [Wachart::Aus, Wachart::Sample, Wachart::WahreSpitze] {
            let y = laufen(&x, art, 1.0);
            for n in Wache::LATENZ..x.len() {
                assert_eq!(y[n], x[n - Wache::LATENZ] as f32, "{art:?}, Sample {n}");
            }
        }
    }

    #[test]
    fn haelt_den_sample_deckel() {
        let mut zustand = 1u64;
        let x: Vec<f64> = (0..20_000)
            .map(|_| {
                zustand = zustand.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                ((zustand >> 40) as f64 / (1u64 << 23) as f64 - 1.0) * 1.6
            })
            .collect();
        let y = laufen(&x, Wachart::Sample, 0.8);
        let spitze = y.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(spitze <= 0.8 + 1e-6, "Sample-Spitze {spitze}");
        // und nimmt nicht mehr als nötig: irgendwo wird der Deckel erreicht
        assert!(spitze > 0.79);
    }

    #[test]
    fn haelt_die_wahre_spitze_bei_boshaften_signalen() {
        let ziel = 0.8912509381337456; // −1 dBFS
        let mut signale: Vec<(&str, Vec<f64>)> = Vec::new();
        // fs/4 bei 45°, Amplitude 1: Samples bei 0,707, wahre Spitze 1,0
        signale.push(("fs/4 45°", (0..6000).map(|n| (TAU * 0.25 * n as f64 + TAU / 8.0).sin()).collect()));
        // fast fs/4: die Lage der Samples wandert durch alle Phasen
        signale.push(("fast fs/4", (0..30_000).map(|n| 1.2 * (TAU * 0.24998 * n as f64).sin()).collect()));
        // Rechteck (ungefiltert): starke Überschwinger zwischen den Samples
        signale.push(("Rechteck", (0..6000).map(|n| if (n / 7) % 2 == 0 { 0.89 } else { -0.89 }).collect()));
        // Impulsfolge mit wechselndem Vorzeichen und Abstand
        signale.push((
            "Impulse",
            (0..6000)
                .map(|n| match n % 37 {
                    0 => 0.89,
                    1 => -0.89,
                    5 => 0.89,
                    6 => 0.89,
                    _ => 0.0,
                })
                .collect(),
        ));
        // Rauschen am Deckel (hart begrenzt): das dichteste Feld von Zwischenspitzen
        let mut zustand = 99u64;
        signale.push((
            "geclipptes Rauschen",
            (0..40_000)
                .map(|_| {
                    zustand = zustand.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    (((zustand >> 40) as f64 / (1u64 << 23) as f64 - 1.0) * 4.0).clamp(-0.8912, 0.8912)
                })
                .collect(),
        ));
        for (name, x) in &signale {
            let y = laufen(x, Wachart::WahreSpitze, ziel);
            let a = wahre_spitze_anhang2(&y);
            let g = wahre_spitze_genau(&y, 8);
            let ueber_a = 20.0 * (a / ziel).log10();
            let ueber_g = 20.0 * (g / ziel).log10();
            eprintln!("{name}: Anhang 2 {ueber_a:+.4} dB, genau (8×) {ueber_g:+.4} dB über dem Ziel");
            assert!(ueber_a <= 0.0005, "{name}: wahre Spitze nach Anhang 2 {ueber_a:+.4} dB über dem Ziel");
            // Gegen einen 64-Punkte-Sinc bleibt ein Rest, umso größer, je mehr das Signal bis zur
            // halben Abtastrate gefüllt ist: Sinus fast nichts, Rechteck 0,1 dB, hart begrenztes
            // weißes Rauschen 0,7 dB (nur mit Anhang 2, ohne den langen Detektor, wären es 0,2
            // und 2 dB). Für solche Folgen hat kein endliches Filter eine obere Schranke.
            let grenze = match *name {
                "geclipptes Rauschen" => 1.0,
                "Rechteck" => 0.15,
                _ => 0.05,
            };
            assert!(ueber_g <= grenze, "{name}: wahre Spitze (genau, 8×) {ueber_g:+.4} dB über dem Ziel");
        }
        // Gegenprobe: ohne Wachstufe liegen die Signale deutlich darüber
        let roh: Vec<f32> = signale[2].1.iter().map(|v| *v as f32).collect();
        assert!(wahre_spitze_anhang2(&roh) > ziel * 1.1);
    }

    #[test]
    fn eine_einzelne_spitze_landet_genau_auf_dem_ziel() {
        // ein Sinus-Burst bei fs/4 mit 45°, weich ein- und ausgeblendet, sonst Stille
        let x: Vec<f64> = (0..3000)
            .map(|n| {
                let h = (-((n as f64 - 1500.0) / 60.0).powi(2)).exp();
                h * (TAU * 0.25 * n as f64 + TAU / 8.0).sin()
            })
            .collect();
        let y = laufen(&x, Wachart::WahreSpitze, 0.5);
        let a = wahre_spitze_anhang2(&y);
        assert!(a <= 0.5 * 1.00005 && a > 0.5 * 0.97, "wahre Spitze {a}");
    }

    #[test]
    fn meldet_die_spitze_am_ausgang() {
        let x: Vec<f64> = (0..4000).map(|n| (TAU * 0.25 * n as f64 + TAU / 8.0).sin()).collect();
        let mut w = Wache::neu(48_000.0);
        let mut gemeldet = 0.0f64;
        let mut y = Vec::new();
        for v in &x {
            let (s, p) = w.schritt(*v, Wachart::WahreSpitze, 0.7);
            y.push(s as f32);
            gemeldet = gemeldet.max(p);
        }
        let a = wahre_spitze_anhang2(&y[500..]);
        assert!(gemeldet >= a * 0.9999 && gemeldet <= a * 1.03, "gemeldet {gemeldet}, gemessen {a}");
    }
}
