//! Spitzen zwischen den Samples (True Peak) schätzen und halten.
//!
//! ## Maßstab
//! ITU-R BS.1770-4, Anhang 2 beschreibt die Messung der wahren Spitze: 4-fach überabtasten mit
//! einem dort abgedruckten FIR (48 Koeffizienten, je Phase 12) und den Betrag nehmen. Dieses
//! Filter ist der Maßstab, an dem ein Deckel in dBTP gemessen wird, auch wenn es kein genauer
//! Interpolator ist: Die Phasen bei ⅜ und ⅝ Sample haben bei Gleichspannung die Verstärkung
//! 0,973 und lesen um 12 kHz bis 0,22 dB zu hoch (Test `anhang2_hat_die_bekannte_welligkeit`).
//! Das Vorbild hält seinen Deckel genau gegen dieses Filter (gemessen, Paket L: Ausgang bei
//! 12 kHz −1,212 dBFS Sample-Spitze, −1,001 dBTP nach Anhang 2).
//!
//! [`Zwischenspitze`] rechnet deshalb je Sample:
//! * die vier Phasen aus Anhang 2 (Lagen ⅛, ⅜, ⅝, ⅞ zwischen zwei Samples) (B),
//! * drei eigene Phasen bei ¼, ½, ¾ (gefensterter Sinc, 12 Stützstellen) (B: Whittaker-Shannon;
//!   Fenster nach Kaiser),
//! * den Betrag des Samples selbst,
//!
//! und liefert das Maximum. Das ist ein Raster von ⅛ Sample; ein Ton bei 20 kHz und 48 kHz wird
//! damit höchstens 0,3 dB zu niedrig gelesen (Test).
//!
//! ## Lage
//! Der Wert, den [`Zwischenspitze::schritt`] nach dem Sample `x[n]` liefert, gilt für das Stück
//! von `x[n − 6]` bis kurz vor `x[n − 5]` ([`VERZUG`] = 6). Die Punkte dazwischen hängen von den
//! zwölf Samples `x[n − 11] … x[n]` ab ([`KERN`]).
//!
//! ## Echtzeit
//! Keine Speicherreservierung, kein Zustand außer den letzten zwölf Samples. Die Summen je
//! Lage rechnet [`super::spaltensumme`] (auf jedem Rechner bitgleich).

use super::spaltensumme::{self, Befehlssatz, Letzte};

/// Stützstellen je Phase
pub const KERN: usize = 12;
/// So viele Samples liegt das beurteilte Stück hinter dem jüngsten Sample
pub const VERZUG: usize = 6;

/// ITU-R BS.1770-4, Anhang 2: Koeffizienten des 4-fach-Interpolators, Phase × Stützstelle (B).
/// `ANHANG2[p][j]` gehört zu `x[n − j]`; Phase `p` liegt `⅛ + p/4` Sample hinter `x[n − 6]`.
pub const ANHANG2: [[f64; KERN]; 4] = [
    [
        0.0017089843750,
        0.0109863281250,
        -0.0196533203125,
        0.0332031250000,
        -0.0594482421875,
        0.1373291015625,
        0.9721679687500,
        -0.1022949218750,
        0.0476074218750,
        -0.0266113281250,
        0.0148925781250,
        -0.0083007812500,
    ],
    [
        -0.0291748046875,
        0.0292968750000,
        -0.0517578125000,
        0.0891113281250,
        -0.1665039062500,
        0.4650878906250,
        0.7797851562500,
        -0.2003173828125,
        0.1015625000000,
        -0.0582275390625,
        0.0330810546875,
        -0.0189208984375,
    ],
    [
        -0.0189208984375,
        0.0330810546875,
        -0.0582275390625,
        0.1015625000000,
        -0.2003173828125,
        0.7797851562500,
        0.4650878906250,
        -0.1665039062500,
        0.0891113281250,
        -0.0517578125000,
        0.0292968750000,
        -0.0291748046875,
    ],
    [
        -0.0083007812500,
        0.0148925781250,
        -0.0266113281250,
        0.0476074218750,
        -0.1022949218750,
        0.9721679687500,
        0.1373291015625,
        -0.0594482421875,
        0.0332031250000,
        -0.0196533203125,
        0.0109863281250,
        0.0017089843750,
    ],
];

fn bessel_i0(x: f64) -> f64 {
    let (mut s, mut t, mut k) = (1.0, 1.0, 1.0);
    while t > 1.0e-17 * s {
        t *= (x / (2.0 * k)).powi(2);
        s += t;
        k += 1.0;
    }
    s
}

/// Zwölf Stützstellen für einen Punkt `lage` Samples hinter `x[n − 6]` (0 < lage < 1):
/// gefensterter Sinc (Kaiser, β = 7,5), Summe 1. Mit zwölf Stützstellen ist kein Interpolator bis
/// 20 kHz genau; dieser liest bis 15 kHz auf 0,01 dB richtig, nie zu hoch, und fällt darüber ab
/// (bei 20 kHz und 48 kHz bis −2 dB in der Mitte zwischen zwei Samples). Dort tragen die Phasen
/// aus Anhang 2. `kern[j]` gehört zu `x[n − j]`.
pub fn sinc_kern(lage: f64) -> [f64; KERN] {
    const BETA: f64 = 7.5;
    let mut kern = [0.0; KERN];
    let mut summe = 0.0;
    for (j, k) in kern.iter_mut().enumerate() {
        // Abstand der Stützstelle x[n − j] vom Punkt (n − 6 + lage)
        let t = 6.0 - j as f64 - lage;
        let sinc = if t.abs() < 1e-12 { 1.0 } else { (std::f64::consts::PI * t).sin() / (std::f64::consts::PI * t) };
        let r = t / 6.5;
        *k = sinc * bessel_i0(BETA * (1.0 - r * r).max(0.0).sqrt()) / bessel_i0(BETA);
        summe += *k;
    }
    for k in kern.iter_mut() {
        *k /= summe;
    }
    kern
}

/// Die sieben Phasen in der Form, in der die Schleife sie braucht: je Stützstelle acht Werte
/// (die achte Spalte ist 0), damit der Compiler acht Phasen auf einmal rechnen kann.
pub type Tabelle = [[f64; 8]; KERN];

/// Größte Verstärkung der vier Phasen aus Anhang 2 bei Gleichspannung (Summe der Koeffizienten
/// einer Phase): 1,0016. Um so viel (0,014 dB) liest der Maßstab tiefe Töne höher, als sie sind.
pub fn anhang2_tief() -> f64 {
    ANHANG2.iter().map(|phase| phase.iter().sum::<f64>()).fold(0.0, f64::max)
}

/// Spalten 0…3: Anhang 2. Spalten 4…6: eigene Phasen bei ¼, ½, ¾.
pub fn tabelle() -> Tabelle {
    let eigen = [sinc_kern(0.25), sinc_kern(0.5), sinc_kern(0.75)];
    let mut t = [[0.0; 8]; KERN];
    for (j, zeile) in t.iter_mut().enumerate() {
        for p in 0..4 {
            zeile[p] = ANHANG2[p][j];
        }
        for p in 0..3 {
            zeile[4 + p] = eigen[p][j];
        }
    }
    t
}

/// Größter Betrag eines Kanals zwischen zwei Samples. Siehe die Doku des Moduls.
#[derive(Clone, Copy, Debug)]
pub struct Zwischenspitze {
    tab: Tabelle,
    /// `h[j] = x[n − j]`
    h: Letzte<f64, KERN>,
    /// welche Fassung der Summe dieser Rechner rechnet (gefragt beim Anlegen)
    satz: Befehlssatz,
    /// Obere L1-Norm-Schranke `max_p Σ|tab[j][p]|` (mit Sicherheitsrand): garantiert `schritt(x) <= l1_schranke * max(|h|)`
    l1_schranke: f64,
}

impl Default for Zwischenspitze {
    fn default() -> Self {
        Zwischenspitze::neu()
    }
}

impl Zwischenspitze {
    pub fn neu() -> Zwischenspitze {
        let tab = tabelle();
        let mut l1_max = 1.0f64;
        for p in 0..7 {
            let l1: f64 = tab.iter().map(|z| z[p].abs()).sum();
            l1_max = l1_max.max(l1);
        }
        Zwischenspitze { tab, h: Letzte::neu(), satz: Befehlssatz::erkennen(), l1_schranke: l1_max * (1.0 + 1.0e-5) }
    }

    /// Exakte L1-Schranke: `|Σ tab[j][p] · h[j]| <= l1_schranke() * max_{0..12}(|h[j]|)`
    #[inline]
    pub fn l1_schranke(&self) -> f64 {
        self.l1_schranke
    }

    #[inline]
    fn schieben(&mut self, x: f64) {
        self.h.schieben(x);
    }

    /// Ein Sample; liefert die größte Spitze (linear, ≥ 0) im Stück ab `x[n − 6]`: das Sample
    /// selbst und die sieben Punkte bis zum nächsten.
    #[inline]
    pub fn schritt(&mut self, x: f64) -> f64 {
        self.schieben(x);
        spaltensumme::groesste_f64(&self.tab, self.h.werte(), self.satz).max(self.h.alt(VERZUG).abs())
    }

    /// Wie [`Zwischenspitze::schritt`], aber nur der Betrag des Samples `x[n − 6]` (Sample-Deckel
    /// statt True Peak). Gleiche Lage, damit beide Betriebsarten zeitgleich sind.
    #[inline]
    pub fn schritt_nur_sample(&mut self, x: f64) -> f64 {
        self.schieben(x);
        self.h.alt(VERZUG).abs()
    }

    /// das Sample `x[n − 6]`, zu dem der zuletzt gelieferte Wert gehört
    #[inline]
    pub fn sample(&self) -> f64 {
        self.h.alt(VERZUG)
    }

    pub fn zuruecksetzen(&mut self) {
        self.h.leeren();
    }
}

/// Stützstellen je Phase im Detektor der Hauptstufe
pub const KERN_HAUPT: usize = 16;
/// So viele Samples liegt das von [`Hauptspitze`] beurteilte Stück hinter dem jüngsten Sample
pub const VERZUG_HAUPT: usize = 8;

/// Spitzendetektor der Hauptstufe: sieben Punkte zwischen zwei Samples (Raster ⅛ Sample), jeder
/// mit 16 Stützstellen (gefensterter Sinc, Kaiser β = 10).
///
/// Anders als [`Zwischenspitze`] ist er nicht der Maßstab für den Deckel, sondern soll einen
/// Ton **unabhängig von der Lage der Samples gleich** lesen: bis 15 kHz (bei 48 kHz) auf
/// 0,001 dB. Die Phasen aus Anhang 2 weichen untereinander um bis zu 0,2 dB ab; folgte die
/// Hauptstufe ihnen, schwankte die Minderung bei einem hohen Ton im Takt der Abtastrate
/// (gemessen: Aliasing −58 dB bei 10 kHz; mit diesem Detektor unter −75 dB). Was Anhang 2 mehr
/// liest, senkt danach die Wachstufe ab, mit Haltezeit und Release, also ohne solches Muster.
/// Über 15 kHz liest der Detektor zu tief (bei 20 kHz bis 1,5 dB); auch das fängt die Wachstufe.
///
/// Der Wert nach dem Sample `x[n]` gilt für das Stück ab `x[n − 8]` ([`VERZUG_HAUPT`]).
#[derive(Clone, Copy, Debug)]
pub struct Hauptspitze {
    tab: [[f64; 8]; KERN_HAUPT],
    h: Letzte<f64, KERN_HAUPT>,
    /// welche Fassung der Summe dieser Rechner rechnet (gefragt beim Anlegen)
    satz: Befehlssatz,
}

impl Default for Hauptspitze {
    fn default() -> Self {
        Hauptspitze::neu()
    }
}

impl Hauptspitze {
    pub fn neu() -> Hauptspitze {
        const BETA: f64 = 10.0;
        let i0b = bessel_i0(BETA);
        let mut tab = [[0.0; 8]; KERN_HAUPT];
        for p in 0..7 {
            let lage = (p + 1) as f64 / 8.0;
            let mut summe = 0.0;
            for (j, zeile) in tab.iter_mut().enumerate() {
                // Abstand der Stützstelle x[n − j] vom Punkt (n − 8 + lage)
                let t = VERZUG_HAUPT as f64 - j as f64 - lage;
                let sinc = (std::f64::consts::PI * t).sin() / (std::f64::consts::PI * t);
                let r = t / (VERZUG_HAUPT as f64 + 0.5);
                zeile[p] = sinc * bessel_i0(BETA * (1.0 - r * r).max(0.0).sqrt()) / i0b;
                summe += zeile[p];
            }
            for zeile in tab.iter_mut() {
                zeile[p] /= summe;
            }
        }
        Hauptspitze { tab, h: Letzte::neu(), satz: Befehlssatz::erkennen() }
    }

    #[inline]
    fn schieben(&mut self, x: f64) {
        self.h.schieben(x);
    }

    /// Ein Sample; liefert die größte Spitze (linear, ≥ 0) im Stück ab `x[n − 8]`.
    #[inline]
    pub fn schritt(&mut self, x: f64) -> f64 {
        self.schieben(x);
        spaltensumme::groesste_f64(&self.tab, self.h.werte(), self.satz).max(self.h.alt(VERZUG_HAUPT).abs())
    }

    /// Nur der Betrag des Samples `x[n − 8]` (Sample-Deckel), gleiche Lage.
    #[inline]
    pub fn schritt_nur_sample(&mut self, x: f64) -> f64 {
        self.schieben(x);
        self.h.alt(VERZUG_HAUPT).abs()
    }

    pub fn zuruecksetzen(&mut self) {
        self.h.leeren();
    }
}

/// Stützstellen je Phase im langen Detektor
pub const KERN_LANG: usize = 64;
/// So viele Samples liegt das von [`Langspitze`] beurteilte Stück hinter dem jüngsten Sample
pub const VERZUG_LANG: usize = 32;

/// Langer Spitzendetektor für die Wachstufe: sieben Punkte zwischen zwei Samples (Raster
/// ⅛ Sample), jeder mit 64 Stützstellen (gefensterter Sinc, Kaiser β = 8; bis 20 kHz bei
/// 48 kHz auf 0,002 dB genau).
///
/// Wozu neben Anhang 2: Dessen zwölf Stützstellen sehen bei Signalen, die bis zur halben
/// Abtastrate gefüllt sind (Rauschen, Becken, hart begrenztes Material, Folgen mit
/// Phasensprung), deutlich weniger als ein längeres Filter, wie es ein guter Wandler oder ein
/// genaues Messgerät hat. Gemessen am Messplatz (Paket L, Wechselfolge): Ein Limiter, der nur
/// Anhang 2 hält, liegt dort am genauen Maß 2 dB über dem Deckel; das Vorbild liegt 0,6 dB
/// darüber, es liest also ebenfalls länger mit.
///
/// Warum 64 und nicht 32 Stützstellen (M, zweiter Schritt des Pakets): Bei Programm lagen die
/// klassischen Stile mit 32 am genauen Maß des Messplatzes bei +0,59 bis +0,71 dBTP, das
/// Vorbild bei +0,38 bis +0,47. Mit 64 sind es +0,02 bis +0,18 dBTP.
///
/// Rechnet in 32 Bit (die Tabelle hat 448 Produkte je Sample; ein Detektor braucht nicht mehr
/// als sieben Stellen). Der Wert nach dem Sample `x[n]` gilt für das Stück ab `x[n − 32]`.
#[derive(Clone, Copy, Debug)]
pub struct Langspitze {
    tab: [[f32; 8]; KERN_LANG],
    h: Letzte<f32, KERN_LANG>,
    /// welche Fassung der Summe dieser Rechner rechnet (gefragt beim Anlegen)
    satz: Befehlssatz,
    /// Exakte L1-Schranke `max_p Σ|tab[j][p]| · (1 + 1e-5)`: garantiert `schritt(x) <= l1_schranke * max(|h|)`
    l1_schranke: f64,
}

impl Default for Langspitze {
    fn default() -> Self {
        Langspitze::neu()
    }
}

impl Langspitze {
    pub fn neu() -> Langspitze {
        const BETA: f64 = 8.0;
        let i0b = bessel_i0(BETA);
        let mut tab = [[0.0f32; 8]; KERN_LANG];
        let mut l1_max = 1.0f64;
        for p in 0..7 {
            let lage = (p + 1) as f64 / 8.0;
            let mut kern = [0.0f64; KERN_LANG];
            let mut summe = 0.0;
            for (j, k) in kern.iter_mut().enumerate() {
                let t = VERZUG_LANG as f64 - j as f64 - lage;
                let sinc = (std::f64::consts::PI * t).sin() / (std::f64::consts::PI * t);
                let r = t / (VERZUG_LANG as f64 + 0.5);
                *k = sinc * bessel_i0(BETA * (1.0 - r * r).max(0.0).sqrt()) / i0b;
                summe += *k;
            }
            let mut l1 = 0.0f64;
            for (j, k) in kern.iter().enumerate() {
                let v = (k / summe) as f32;
                tab[j][p] = v;
                l1 += (v as f64).abs();
            }
            l1_max = l1_max.max(l1);
        }
        Langspitze { tab, h: Letzte::neu(), satz: Befehlssatz::erkennen(), l1_schranke: l1_max * (1.0 + 1.0e-5) }
    }

    /// Exakte L1-Schranke: `schritt(x) <= l1_schranke() * max_{0..64}(|h[j]|)`
    #[inline]
    pub fn l1_schranke(&self) -> f64 {
        self.l1_schranke
    }

    /// Ein Sample; liefert die größte Spitze (linear, ≥ 0) im Stück ab `x[n − 32]`: das Sample
    /// selbst und die sieben Punkte bis zum nächsten.
    #[inline]
    pub fn schritt(&mut self, x: f64) -> f64 {
        self.h.schieben(x as f32);
        let m = spaltensumme::groesste_f32(&self.tab, self.h.werte(), self.satz).max(self.h.alt(VERZUG_LANG).abs());
        // ein Hauch darüber gleicht das Runden in 32 Bit aus
        m as f64 * (1.0 + 1.0e-6)
    }

    /// Nur das Sample merken, nichts rechnen (wenn die wahre Spitze gerade nicht gefragt ist).
    #[inline]
    pub fn schritt_leer(&mut self, x: f64) {
        self.h.schieben(x as f32);
    }

    pub fn zuruecksetzen(&mut self) {
        self.h.leeren();
    }
}

/// Wahre Spitze eines ganzen Signals nach BS.1770-4 Anhang 2 (4-fach, die vier Phasen) und
/// zusätzlich der größte Sample-Betrag. Für Tests und Messberichte, nicht für den Audio-Thread.
pub fn wahre_spitze_anhang2(x: &[f32]) -> f64 {
    let mut m = 0.0f64;
    for (n, v) in x.iter().enumerate() {
        m = m.max((*v as f64).abs());
        if n + 1 >= KERN {
            for phase in &ANHANG2 {
                let mut s = 0.0;
                for (j, k) in phase.iter().enumerate() {
                    s += k * x[n - j] as f64;
                }
                m = m.max(s.abs());
            }
        }
    }
    m
}

/// Wahre Spitze eines ganzen Signals mit einem langen gefensterten Sinc auf einem Raster von
/// 1/`faktor` Sample (genaue Gegenprobe zu Anhang 2). Für Tests und Messberichte.
pub fn wahre_spitze_genau(x: &[f32], faktor: usize) -> f64 {
    const HALB: isize = 32;
    const BETA: f64 = 12.0;
    let i0b = bessel_i0(BETA);
    let mut m = x.iter().fold(0.0f64, |a, v| a.max((*v as f64).abs()));
    for k in 1..faktor {
        let lage = k as f64 / faktor as f64;
        // Kern für den Punkt (n + lage): Stützstellen n − HALB + 1 … n + HALB
        let kern: Vec<f64> = (-HALB + 1..=HALB)
            .map(|i| {
                let t = i as f64 - lage;
                let r = t / (HALB as f64 + 0.5);
                let sinc = (std::f64::consts::PI * t).sin() / (std::f64::consts::PI * t);
                sinc * bessel_i0(BETA * (1.0 - r * r).max(0.0).sqrt()) / i0b
            })
            .collect();
        let summe: f64 = kern.iter().sum();
        for n in (HALB as usize - 1)..x.len().saturating_sub(HALB as usize) {
            let mut s = 0.0;
            for (j, c) in kern.iter().enumerate() {
                s += c * x[n + 1 + j - HALB as usize] as f64;
            }
            m = m.max((s / summe).abs());
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    fn betrag(kern: &[f64; KERN], f: f64) -> f64 {
        let (mut re, mut im) = (0.0, 0.0);
        for (j, k) in kern.iter().enumerate() {
            re += k * (TAU * f * j as f64).cos();
            im -= k * (TAU * f * j as f64).sin();
        }
        (re * re + im * im).sqrt()
    }

    #[test]
    fn anhang2_hat_die_bekannte_welligkeit() {
        // Summen der Phasen: 1,0016 und 0,9730 (so steht das Filter in der Empfehlung)
        let summen: Vec<f64> = ANHANG2.iter().map(|p| p.iter().sum()).collect();
        assert!((summen[0] - 1.00159).abs() < 1e-4 && (summen[3] - 1.00159).abs() < 1e-4, "{summen:?}");
        assert!((summen[1] - 0.97302).abs() < 1e-4 && (summen[2] - 0.97302).abs() < 1e-4, "{summen:?}");
        // die mittleren Phasen lesen um 12 kHz (bei 48 kHz) 0,22 dB zu hoch
        let hoch = (0..=500).map(|i| 20.0 * betrag(&ANHANG2[1], i as f64 / 1000.0).log10()).fold(f64::MIN, f64::max);
        assert!((hoch - 0.222).abs() < 0.01, "größte Überhöhung {hoch} dB");
        // Phase 3 ist Phase 0 rückwärts, Phase 2 ist Phase 1 rückwärts
        for j in 0..KERN {
            assert_eq!(ANHANG2[0][j], ANHANG2[3][KERN - 1 - j]);
            assert_eq!(ANHANG2[1][j], ANHANG2[2][KERN - 1 - j]);
        }
    }

    #[test]
    fn eigene_phasen_sind_im_nutzband_genau() {
        for lage in [0.25, 0.5, 0.75] {
            let k = sinc_kern(lage);
            assert!((k.iter().sum::<f64>() - 1.0).abs() < 1e-12);
            for hz in [100.0, 1000.0, 5000.0, 10_000.0, 15_000.0] {
                let b = 20.0 * betrag(&k, hz / 48_000.0).log10();
                assert!(b.abs() < 0.01, "Lage {lage}, {hz} Hz: {b} dB");
            }
            // darüber nie zu hoch, bei 20 kHz höchstens 2,1 dB zu tief
            let mut hoch = f64::MIN;
            for i in 0..=400 {
                hoch = hoch.max(20.0 * betrag(&k, i as f64 * 50.0 / 48_000.0).log10());
            }
            assert!(hoch < 0.01, "Lage {lage}: liest bis {hoch} dB zu hoch");
            let b = 20.0 * betrag(&k, 20_000.0 / 48_000.0).log10();
            assert!(b > -2.1 && b < 0.01, "Lage {lage}, 20 kHz: {b} dB");
        }
    }

    #[test]
    fn langspitze_ist_bis_20_khz_genau_und_sieht_was_anhang2_nicht_sieht() {
        // Töne bis 20 kHz: nie zu hoch, höchstens um das Raster von 1/8 Sample zu tief
        for hz in [997.0f64, 9973.0, 14_983.0, 19_001.0, 20_000.0] {
            let mut z = Langspitze::neu();
            let periode = (48_000.0 / hz).ceil() as usize + 1;
            let (mut lo, mut hi, mut fenster) = (f64::MAX, 0.0f64, 0.0f64);
            for n in 0..60_000 {
                fenster = fenster.max(z.schritt((TAU * hz / 48_000.0 * n as f64).sin()));
                if n % periode == periode - 1 {
                    if n > 2000 {
                        lo = lo.min(fenster);
                        hi = hi.max(fenster);
                    }
                    fenster = 0.0;
                }
            }
            let raster = 20.0 * (std::f64::consts::PI * hz / 48_000.0 / 8.0).cos().log10();
            assert!(20.0 * hi.log10() < 0.004 && 20.0 * lo.log10() > raster - 0.004, "{hz} Hz: {} … {} dB (Raster {raster})", 20.0 * lo.log10(), 20.0 * hi.log10());
        }
        // Wechselfolge mit Phasensprung alle 8 Samples: die wahre Spitze liegt weit über den
        // Samples; der lange Detektor sieht davon deutlich mehr als Anhang 2
        let x: Vec<f32> = (0..4000).map(|n| if (n + n / 8) % 2 == 0 { 0.5 } else { -0.5 }).collect();
        let mut z = Langspitze::neu();
        let lang = x.iter().fold(0.0f64, |m, v| m.max(z.schritt(*v as f64)));
        let kurz = wahre_spitze_anhang2(&x);
        let genau = wahre_spitze_genau(&x, 8);
        assert!(lang > kurz * 1.1, "lang {lang}, Anhang 2 {kurz}");
        // … und mindestens so viel wie die Gegenprobe (64 Punkte, breiteres Fenster β = 12);
        // mit dem schmaleren Fenster β = 8 sind es bei dieser Folge 5 % mehr
        assert!(lang > genau * 0.99 && lang < genau * 1.08, "lang {lang}, 64-Punkte-Sinc {genau}");
        // Lage: ein einzelnes Sample erscheint VERZUG_LANG Samples später
        let mut z = Langspitze::neu();
        let antwort: Vec<f64> = (0..140).map(|n| z.schritt(if n == 0 { 1.0 } else { 0.0 })).collect();
        assert!((antwort[VERZUG_LANG] - 1.0).abs() < 1e-5);
        assert!(antwort[KERN_LANG + 1..].iter().all(|v| *v == 0.0));
    }

    #[test]
    fn hauptspitze_liest_ueber_alle_lagen_gleich() {
        // Der Detektor der Hauptstufe: ein Ton bis 15 kHz wird unabhängig von der Lage der Samples
        // auf 0,003 dB gleich gelesen (sonst schwankte die Minderung im Takt der Abtastrate)
        for hz in [997.0f64, 5003.0, 9973.0, 12_007.0, 14_983.0] {
            let mut z = Hauptspitze::neu();
            let periode = (48_000.0 / hz).ceil() as usize + 1;
            let (mut lo, mut hi, mut fenster) = (f64::MAX, 0.0f64, 0.0f64);
            for n in 0..60_000 {
                fenster = fenster.max(z.schritt((TAU * hz / 48_000.0 * n as f64).sin()));
                if n % periode == periode - 1 {
                    if n > 2000 {
                        lo = lo.min(fenster);
                        hi = hi.max(fenster);
                    }
                    fenster = 0.0;
                }
            }
            // die Spitze liegt auf einem Raster von 1/8 Sample: höchstens cos(π · f/fs / 8) darunter
            let raster = 20.0 * (std::f64::consts::PI * hz / 48_000.0 / 8.0).cos().log10();
            assert!(20.0 * hi.log10() < 0.003 && 20.0 * lo.log10() > raster - 0.003, "{hz} Hz: {} … {} dB (Raster {raster})", 20.0 * lo.log10(), 20.0 * hi.log10());
        }
        // Lage: ein einzelnes Sample erscheint VERZUG_HAUPT Samples später
        let mut z = Hauptspitze::neu();
        let antwort: Vec<f64> = (0..40).map(|n| z.schritt(if n == 0 { 1.0 } else { 0.0 })).collect();
        assert_eq!(antwort[VERZUG_HAUPT], 1.0);
        assert!(antwort[KERN_HAUPT + 1..].iter().all(|v| *v == 0.0));
        let mut z = Hauptspitze::neu();
        let e: Vec<f64> = (0..40).map(|n| z.schritt_nur_sample(if n == 2 { -0.5 } else { 0.0 })).collect();
        assert_eq!(e[2 + VERZUG_HAUPT], 0.5);
        assert_eq!(e.iter().filter(|v| **v != 0.0).count(), 1);
    }

    #[test]
    fn misst_die_spitze_eines_sinus_unabhaengig_von_der_lage_der_samples() {
        // fs/4 bei 45°: die Samples liegen 3,01 dB unter der Spitze
        let mut z = Zwischenspitze::neu();
        let mut m = 0.0f64;
        let mut s = 0.0f64;
        for n in 0..2000 {
            let x = (TAU * 0.25 * n as f64 + TAU / 8.0).sin();
            let v = z.schritt(x);
            if n > 100 {
                m = m.max(v);
                s = s.max(x.abs());
            }
        }
        assert!((20.0 * s.log10() + 3.0103).abs() < 0.001, "Samples: {} dB", 20.0 * s.log10());
        // Anhang 2 liest hier (12 kHz) bis 0,22 dB zu hoch, nie zu tief
        assert!(20.0 * m.log10() > -0.02 && 20.0 * m.log10() < 0.23, "wahre Spitze {} dB", 20.0 * m.log10());
        // andere Töne: nie mehr als 0,3 dB zu tief, nie mehr als 0,23 dB zu hoch
        for hz in [997.0f64, 5003.0, 10_007.0, 15_013.0, 19_001.0, 20_000.0] {
            let mut z = Zwischenspitze::neu();
            let (mut lo, mut hi) = (f64::MAX, 0.0f64);
            let periode = (48_000.0 / hz).ceil() as usize + 1;
            let mut fenster = 0.0f64;
            for n in 0..40_000 {
                fenster = fenster.max(z.schritt((TAU * hz / 48_000.0 * n as f64).sin()));
                if n % periode == periode - 1 {
                    if n > 2000 {
                        lo = lo.min(fenster);
                        hi = hi.max(fenster);
                    }
                    fenster = 0.0;
                }
            }
            assert!(20.0 * lo.log10() > -0.3 && 20.0 * hi.log10() < 0.23, "{hz} Hz: {} … {} dB", 20.0 * lo.log10(), 20.0 * hi.log10());
        }
    }

    #[test]
    fn lage_und_stille() {
        // Ein einzelnes Sample: sein Betrag erscheint genau VERZUG Samples später
        let mut z = Zwischenspitze::neu();
        let mut antwort = Vec::new();
        for n in 0..30 {
            antwort.push(z.schritt(if n == 0 { 1.0 } else { 0.0 }));
        }
        assert_eq!(antwort[VERZUG], 1.0);
        assert_eq!(z.sample(), 0.0);
        assert!(antwort[KERN + 1..].iter().all(|v| *v == 0.0), "nach zwölf Samples ist der Impuls vergessen");
        let mut z = Zwischenspitze::neu();
        let mut e = Vec::new();
        for n in 0..30 {
            e.push(z.schritt_nur_sample(if n == 3 { -0.5 } else { 0.0 }));
        }
        assert_eq!(e[3 + VERZUG], 0.5);
        assert_eq!(e.iter().filter(|v| **v != 0.0).count(), 1);
    }

    #[test]
    fn gegenproben_stimmen_mit_dem_detektor_ueberein() {
        let x: Vec<f32> = (0..4000).map(|n| (TAU * 0.25 * n as f64 + TAU / 8.0).sin() as f32 * 0.5).collect();
        let a = wahre_spitze_anhang2(&x);
        let g = wahre_spitze_genau(&x, 16);
        assert!((20.0 * g.log10() + 6.02).abs() < 0.01, "genau: {} dB", 20.0 * g.log10());
        assert!(20.0 * a.log10() > -6.03 && 20.0 * a.log10() < -5.79, "Anhang 2: {} dB", 20.0 * a.log10());
        let mut z = Zwischenspitze::neu();
        let d = x.iter().fold(0.0f64, |m, v| m.max(z.schritt(*v as f64)));
        assert!(d >= a - 1e-9 && d >= g * 0.99, "Detektor {d} gegen {a} und {g}");
    }
}
