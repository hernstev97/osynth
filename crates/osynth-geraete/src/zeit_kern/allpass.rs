//! Allpass- & Diffusions-Bausteine:
//! * [`Allpass1`]: Verzögerungs-Allpass 1. Ordnung (Schroeder/Dattorro), optional moduliert.
//! * [`AllpassBiquad1`]: Einheits-Allpass 1. Ordnung (Phaser-Stufen & Dispersion).
//! * [`AllpassBiquad2`]: TPT-SVF-Allpass 2. Ordnung (unbedingt stabil unter Modulation;
//!   Federhall-Dispersion & 0304 Phaser-Kaskaden).
//! * [`DispersionsKette`]: Gestimmte Allpass-Kaskade für echtes Federhall-„Drip/Boing“.
//! * [`DiffusorKette4`]: 4-stufiger modulierter Eingangs-/Smear-Diffusor.
use super::verzoegerung::{Verzoegerung, bereinigen};
use std::f64::consts::PI;

/// Verzögerungs-Allpass 1. Ordnung (Schroeder/Dattorro) mit exaktem Einheitsbetrag.
///
/// `(B)` `v = x − g · d`, `y = d + g · v`, `buf ← v`. Für `|g| < 1` unbedingt passiv und
/// phasendrehend ohne Amplitudenfärbung.
#[derive(Clone, Debug)]
pub struct Allpass1 {
    verz: Verzoegerung,
}

impl Allpass1 {
    pub fn neu(max_samples: usize) -> Self {
        Allpass1 { verz: Verzoegerung::neu(max_samples) }
    }

    /// Ganzzahlige Verzögerung (schnell, z. B. für feste Diffusoren).
    #[inline]
    pub fn schritt(&mut self, x: f64, verzoegerung: usize, g: f64) -> f64 {
        let g = g.clamp(-0.96, 0.96);
        let d = self.verz.lesen_ganz(verzoegerung);
        let v = bereinigen(x) - g * d;
        self.verz.schreiben(v);
        bereinigen(d + g * v)
    }

    /// Fraktionelle, modulierte Verzögerung mit 4-Punkt-Hermite-Interpolation (gegen metallische
    /// stehende Wellen in Hall-Tanks und Diffusoren).
    #[inline]
    pub fn schritt_moduliert(&mut self, x: f64, verzoegerung: f64, g: f64) -> f64 {
        let g = g.clamp(-0.96, 0.96);
        let d = self.verz.lesen_hermite(verzoegerung);
        let v = bereinigen(x) - g * d;
        self.verz.schreiben(v);
        bereinigen(d + g * v)
    }

    /// Liest einen inneren Abgriff aus dem Allpass-Speicher (z. B. für Dattorro-Multi-Tap-Plate).
    #[inline]
    pub fn abgriff(&self, verzoegerung: usize) -> f64 {
        self.verz.lesen_ganz(verzoegerung)
    }

    /// O(1)-Stille-Fortschritt für den Ringpuffer (blockgrößen-invariant).
    #[inline]
    pub fn stille_vorruecken(&mut self, n: usize) {
        self.verz.stille_vorruecken(n);
    }

    #[inline]
    pub fn markieren_unrein(&mut self) {
        self.verz.markieren_unrein();
    }

    pub fn zuruecksetzen(&mut self) {
        self.verz.zuruecksetzen();
    }
}

/// Einheits-Allpass 1. Ordnung: `H(z) = (a + z⁻¹) / (1 + a · z⁻¹)`.
///
/// Direkt wiederverwendbar für Phaser-Kaskaden (0304) und Dispersionsfilter.
#[derive(Clone, Copy, Debug, Default)]
pub struct AllpassBiquad1 {
    a: f64,
    x1: f64,
    y1: f64,
}

impl AllpassBiquad1 {
    pub fn neu(a: f64) -> Self {
        AllpassBiquad1 { a: a.clamp(-0.995, 0.995), x1: 0.0, y1: 0.0 }
    }

    /// Koeffizient `a` für eine 90°-Übergangsfrequenz `hz` bei `abtastrate`.
    #[inline]
    pub fn koeff_aus_freq(hz: f64, abtastrate: f64) -> f64 {
        let f = hz.clamp(10.0, abtastrate * 0.45);
        let t = (PI * f / abtastrate).tan();
        ((t - 1.0) / (t + 1.0)).clamp(-0.995, 0.995)
    }

    #[inline]
    pub fn setzen_a(&mut self, a: f64) {
        if a.is_finite() {
            self.a = a.clamp(-0.995, 0.995);
        }
    }

    #[inline]
    pub fn setzen_freq(&mut self, hz: f64, abtastrate: f64) {
        self.a = Self::koeff_aus_freq(hz, abtastrate);
    }

    #[inline]
    pub fn schritt(&mut self, x: f64) -> f64 {
        let x = bereinigen(x);
        let y = bereinigen(self.a * (x - self.y1) + self.x1);
        self.x1 = x;
        self.y1 = y;
        y
    }

    #[inline]
    pub fn still(&self) -> bool {
        self.x1.abs() < 1e-18 && self.y1.abs() < 1e-18
    }

    pub fn zuruecksetzen(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }
}

/// TPT-SVF-Allpass 2. Ordnung (`(B)` Zavalishin, „The Art of VA Filter Design“).
///
/// Exakter Einheitsbetrag `|H(e^{jω})| = 1` bei allen Frequenzen, unbedingt stabil selbst bei
/// schneller Audio-Rate-Modulation. Grundlage für Federhall-Dispersion und 2.-Ordnung-Phaser (0304).
#[derive(Clone, Copy, Debug)]
pub struct AllpassBiquad2 {
    g: f64,
    k: f64,
    a1: f64,
    a2: f64,
    a3: f64,
    ic1: f64,
    ic2: f64,
}

impl Default for AllpassBiquad2 {
    fn default() -> Self {
        Self::neu(1000.0, 0.707, 48_000.0)
    }
}

impl AllpassBiquad2 {
    pub fn neu(hz: f64, guete: f64, abtastrate: f64) -> Self {
        let mut s = AllpassBiquad2 { g: 0.0, k: 1.0, a1: 0.0, a2: 0.0, a3: 0.0, ic1: 0.0, ic2: 0.0 };
        s.setzen(hz, guete, abtastrate);
        s
    }

    #[inline]
    pub fn setzen(&mut self, hz: f64, guete: f64, abtastrate: f64) {
        let sr = abtastrate.max(1000.0);
        let f = hz.clamp(20.0, sr * 0.45);
        let q = guete.clamp(0.15, 20.0);
        let g = (PI * f / sr).tan();
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        self.g = g;
        self.k = k;
        self.a1 = a1;
        self.a2 = a2;
        self.a3 = a3;
    }

    #[inline]
    pub fn schritt(&mut self, x: f64) -> f64 {
        let x = bereinigen(x);
        let v3 = x - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = bereinigen(2.0 * v1 - self.ic1);
        self.ic2 = bereinigen(2.0 * v2 - self.ic2);
        bereinigen(x - 2.0 * self.k * v1)
    }

    #[inline]
    pub fn still(&self) -> bool {
        self.ic1.abs() < 1e-18 && self.ic2.abs() < 1e-18
    }

    pub fn zuruecksetzen(&mut self) {
        self.ic1 = 0.0;
        self.ic2 = 0.0;
    }
}

/// Höchstzahl an Stufen 2. Ordnung in [`DispersionsKette`] (24 × 2 = 48. Ordnung, zero-alloc).
pub const MAX_DISPERSION_STUFEN: usize = 24;

/// Gestimmte Allpass-Dispersionskette für frequenzabhängige Gruppenlaufzeit (Federhall-„Drip/Boing“).
///
/// `(B)` Nach Abel, Berners, Costello & Smith (AES 2006) und Parker & Bilbao (DAFx 2009) erzeugt
/// eine Kaskade gestimmter Allpässe um die Übergangsfrequenz einer Schraubenfeder (typisch
/// 1,2–3,8 kHz) eine deutlich höhere Gruppenlaufzeit im oberen Mitten-/Präsenzband gegenüber
/// den Tiefen → das charakteristische „Chirp/Drip“ eines Federhalls.
#[derive(Clone, Debug)]
pub struct DispersionsKette {
    stufen: [AllpassBiquad2; MAX_DISPERSION_STUFEN],
    anzahl: usize,
    abtastrate: f64,
    eck_hz: f64,
    guete: f64,
}

impl DispersionsKette {
    /// Baut eine Federhall-Dispersionskette mit `anzahl` (1…24) Allpässen 2. Ordnung um `eck_hz`.
    pub fn neu(abtastrate: f64, anzahl: usize, eck_hz: f64, guete: f64) -> Self {
        let mut k = DispersionsKette {
            stufen: [AllpassBiquad2::default(); MAX_DISPERSION_STUFEN],
            anzahl: anzahl.clamp(1, MAX_DISPERSION_STUFEN),
            abtastrate: abtastrate.max(1000.0),
            eck_hz: 0.0,
            guete: 0.0,
        };
        k.stimmen(eck_hz, guete);
        k
    }

    /// Stimmt die Kaskade neu (sanft gestaffelt um `eck_hz`, um breite musikalische Dispersion statt
    /// einer schmalbandigen Einzelresonanz zu erzeugen).
    pub fn stimmen(&mut self, eck_hz: f64, guete: f64) {
        let e = eck_hz.clamp(350.0, self.abtastrate * 0.35);
        let q = guete.clamp(0.4, 8.0);
        if (e - self.eck_hz).abs() < 0.5 && (q - self.guete).abs() < 1e-4 {
            return;
        }
        self.eck_hz = e;
        self.guete = q;
        let n = self.anzahl;
        for i in 0..n {
            // Gleichmäßige logarithmische Staffelung über ±32 % um die Übergangsfrequenz
            let u = if n > 1 { i as f64 / (n - 1) as f64 - 0.5 } else { 0.0 };
            let f = e * 2.0f64.powf(u * 0.75);
            self.stufen[i].setzen(f, q, self.abtastrate);
        }
    }

    #[inline]
    pub fn schritt(&mut self, mut x: f64) -> f64 {
        for i in 0..self.anzahl {
            x = self.stufen[i].schritt(x);
        }
        x
    }

    pub fn zuruecksetzen(&mut self) {
        for s in &mut self.stufen[..self.anzahl] {
            s.zuruecksetzen();
        }
    }
}

/// 4-stufiger modulierter Allpass-Diffusor (für Reverb-Eingangsdiffusion & Delay-Smear).
#[derive(Clone, Debug)]
pub struct DiffusorKette4 {
    stufen: [Allpass1; 4],
    basis_samples: [f64; 4],
    mod_hub: [f64; 4],
}

impl DiffusorKette4 {
    /// `zeiten_ms`: 4 teilerfremde Zeiten in Millisekunden (z. B. `[4.77, 3.60, 12.73, 9.31]`).
    pub fn neu(abtastrate: f64, zeiten_ms: [f64; 4]) -> Self {
        let sr = abtastrate.max(1000.0);
        let basis_samples = zeiten_ms.map(|ms| (ms.max(0.5) * 0.001 * sr).max(4.0));
        let max_mod = (0.0025 * sr).ceil() as usize;
        let stufen = std::array::from_fn(|i| {
            let max_s = (basis_samples[i] * 2.2).ceil() as usize + max_mod + 16;
            Allpass1::neu(max_s)
        });
        let mod_hub = [0.22, -0.31, 0.45, -0.38].map(|ms| ms * 0.001 * sr);
        DiffusorKette4 { stufen, basis_samples, mod_hub }
    }

    /// Rechnet ein Sample durch alle 4 Diffusionsstufen.
    /// `g_paar`: `(g12, g34)` Allpass-Rückkopplungsfaktoren (`0.0` = reiner Durchlass mit minimaler
    /// Verzögerung; typisch `0.62..0.75`). `skala`: Zeitskalierung (`0.3..2.0`).
    /// `lfo_q`: Quadratur-LFO `(sin, cos)` in `[-1, 1]` für subtile Modulation gegen stehende Wellen.
    #[inline]
    pub fn schritt(&mut self, mut x: f64, g_paar: (f64, f64), skala: f64, lfo_q: (f64, f64), mod_tiefe: f64) -> f64 {
        let sk = skala.clamp(0.25, 2.0);
        let mt = mod_tiefe.clamp(0.0, 1.0);
        let mods = [lfo_q.0, lfo_q.1, -lfo_q.0, -lfo_q.1];
        let gs = [g_paar.0, g_paar.0, g_paar.1, g_paar.1];
        for i in 0..4 {
            let d = (self.basis_samples[i] * sk + self.mod_hub[i] * mods[i] * mt).max(2.0);
            x = self.stufen[i].schritt_moduliert(x, d, gs[i]);
        }
        x
    }

    #[inline]
    pub fn stille_vorruecken(&mut self, n: usize) {
        for s in &mut self.stufen {
            s.stille_vorruecken(n);
        }
    }

    #[inline]
    pub fn markieren_unrein(&mut self) {
        for s in &mut self.stufen {
            s.markieren_unrein();
        }
    }

    pub fn zuruecksetzen(&mut self) {
        for s in &mut self.stufen {
            s.zuruecksetzen();
        }
    }
}

/// Anzahl der zyklisch umlaufenden Allpass-2.-Ordnung-Stufen im [`BarberpoleKette`]-Phaser.
pub const BARBERPOLE_STUFEN: usize = 6;

/// Endlos-Phaser-Allpass-Kaskade („Barberpole“) ohne Umkehrpunkt (Shepard-Risset-Allpass-Ring).
///
/// `(B)` 6 kaskadierte TPT-SVF-Allpässe 2. Ordnung ([`AllpassBiquad2`]), die gleichmäßig im
/// logarithmischen Frequenzraum (`f_min … f_max`, ~9,5 Oktaven) umlaufen. Weil ein Allpass
/// 2. Ordnung sowohl weit unterhalb als auch weit oberhalb seiner Mittenfrequenz exakt `+1` (0°/360°)
/// liefert und an den Umlaufrändern zusätzlich weich per Raised-Cosine auf Bypass geblendet wird,
/// verschwindet jede Stufe am Bandrand klick- und sprungfrei und taucht am gegenüberliegenden Rand
/// nahtlos wieder auf. Dadurch entsteht ein endloser Aufwärts- oder Abwärts-Phaser-Sweep mit
/// vollen −∞-dB-Kerben und vollständig passiver Rückkopplungs-Stabilität (`|H| ≤ 1`).
#[derive(Clone, Debug)]
pub struct BarberpoleKette {
    stufen: [AllpassBiquad2; BARBERPOLE_STUFEN],
    /// Letzte Umlauf-Epoche je Stufe, um beim Rand-Umschlag die Zustandsvariablen bei Blend = 0 zu nullen
    epochen: [i64; BARBERPOLE_STUFEN],
    /// Aktuelle Blend-Gewichte (0 am Rand, 1 im hörbaren Hauptband)
    blenden: [f64; BARBERPOLE_STUFEN],
    /// Aktuelle Kerbenfrequenzen in Hz (für Telemetrie/Tests)
    frequenzen: [f64; BARBERPOLE_STUFEN],
    abtastrate: f64,
}

impl BarberpoleKette {
    pub fn neu(abtastrate: f64) -> Self {
        let sr = abtastrate.max(8000.0);
        BarberpoleKette {
            stufen: [AllpassBiquad2::default(); BARBERPOLE_STUFEN],
            epochen: [0; BARBERPOLE_STUFEN],
            blenden: [1.0; BARBERPOLE_STUFEN],
            frequenzen: [1000.0; BARBERPOLE_STUFEN],
            abtastrate: sr,
        }
    }

    /// Berechnet die 6 Kerbenfrequenzen und Rand-Blenden für eine unbegrenzte kontinuierliche
    /// `umlauf_phase` (steigt für Aufwärts-, fällt für Abwärts-Sweep).
    ///
    /// * `zentrum_hz`: verschiebt den gesamten logarithmischen Ring relativ zur Mitte (Standard ~900 Hz)
    /// * `guete`: Schärfe/Breite der Kerben (`0.45…4.0`)
    /// * `tiefe`: Ausblendtiefe der Randfenster (`0.0..=1.0`; bei `0.0` statische sanfte Kerben)
    pub fn aktualisieren(&mut self, umlauf_phase: f64, zentrum_hz: f64, guete: f64, tiefe: f64) {
        let sr = self.abtastrate;
        let f_min = 18.0f64;
        let f_max = (sr * 0.44).max(8000.0);
        let spanne_log = (f_max / f_min).ln();
        // Zentrum verschiebt die Phase sanft im Log-Frequenzraum (Referenz 900 Hz)
        let z_shift = ((zentrum_hz.clamp(80.0, 6000.0) / 900.0).ln() / spanne_log).clamp(-0.35, 0.35);
        let q = guete.clamp(0.45, 4.5);
        let t = tiefe.clamp(0.0, 1.0);
        let n = BARBERPOLE_STUFEN as f64;
        const RAND: f64 = 0.08;

        for i in 0..BARBERPOLE_STUFEN {
            let ges = umlauf_phase + (i as f64) / n + z_shift;
            let epoche = ges.floor() as i64;
            let u = ges - ges.floor(); // [0, 1)
            if epoche != self.epochen[i] {
                self.epochen[i] = epoche;
                self.stufen[i].zuruecksetzen();
            }
            let f = (f_min * (u * spanne_log).exp()).clamp(f_min, f_max);
            self.frequenzen[i] = f;
            self.stufen[i].setzen(f, q, sr);
            // Weiches Raised-Cosine-Fenster an beiden Bandrändern (0 exakt am Wrap, 1 im gesamten Hörbereich)
            let w = if u < RAND {
                0.5 * (1.0 - (PI * u / RAND).cos())
            } else if u > 1.0 - RAND {
                0.5 * (1.0 - (PI * (1.0 - u) / RAND).cos())
            } else {
                1.0
            };
            self.blenden[i] = w * (0.25 + 0.75 * t);
        }
    }

    #[inline]
    pub fn schritt(&mut self, mut x: f64) -> f64 {
        x = bereinigen(x);
        for i in 0..BARBERPOLE_STUFEN {
            let b = self.blenden[i];
            if b <= 1e-6 {
                continue;
            }
            let ap = self.stufen[i].schritt(x);
            x = bereinigen(x + (ap - x) * b);
        }
        x
    }

    /// Aktuelle Kerbenfrequenzen (Hz) aller 6 umlaufenden Stufen.
    #[inline]
    pub fn frequenzen(&self) -> &[f64; BARBERPOLE_STUFEN] {
        &self.frequenzen
    }

    /// Aktuelle Rand-Blenden (`0..=1`) aller 6 Stufen.
    #[inline]
    pub fn blenden(&self) -> &[f64; BARBERPOLE_STUFEN] {
        &self.blenden
    }

    #[inline]
    pub fn still(&self) -> bool {
        self.stufen.iter().all(|s| s.still())
    }

    /// Leert nur die Filterzustände (bewahrt Epochen für nahtlose Umlauf-Fortsetzung).
    pub fn zustand_leeren(&mut self) {
        for s in &mut self.stufen {
            s.zuruecksetzen();
        }
    }

    pub fn zuruecksetzen(&mut self) {
        for i in 0..BARBERPOLE_STUFEN {
            self.stufen[i].zuruecksetzen();
            self.epochen[i] = 0;
        }
    }
}
