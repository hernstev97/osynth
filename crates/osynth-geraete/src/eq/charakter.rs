//! Klangfärbung des Kanal-EQ (OSY-59): „Sauber“, „Dezent“, „Warm“
//! ([`osynth_modell::EqCharakter`]; die Vorbilder heißen Clean, Subtle, Warm).
//!
//! # Was am Vorbild gemessen ist (M)
//! Obertöne bei 50, 100, 1000 und 5000 Hz, −36 … 0 dBFS, ohne Band und mit Bändern
//! (`docs/messungen/messplatz/q1-eq-filter-phase/bericht.md`):
//!
//! * **Clean:** nichts (Klirr unter −170 dB).
//! * **Subtle:** bis −6 dBFS nichts Messbares (unter −110 dBc). Bei 0 dBFS im Bass (50 und
//!   100 Hz) setzen 2. bis 5. Harmonische gemeinsam bei rund −45 dBc ein, bei 1 kHz erst bei
//!   −92 dBc, bei 5 kHz gar nicht; mit +6 dBFS bei 5 kHz dann −33 dBc. Gerade und ungerade etwa
//!   gleich stark. Das ist eine Begrenzung, die fast erst an der Vollaussteuerung greift, eine
//!   Polarität früher trifft als die andere und den Bass eher als die Höhen (wie der Kern
//!   eines Übertragers, dessen Fluss mit fallender Frequenz steigt).
//! * **Warm:** eine 2. Harmonische, die genau mit dem Pegel wächst (bei 1 kHz −27,9 dBc bei
//!   0 dBFS, −39,9 dBc bei −12 dBFS), unter 100 Hz 6 dB stärker; dazu +0,55 dB Pegel, ein
//!   Hochpass bei 5 Hz und dieselbe Art Begrenzung, aber erst deutlich über 0 dBFS.
//! * Beide Modi des Vorbilds rauschen (rund −105 dBFS) und melden 3 Samples Latenz.
//!
//! # Was hier gebaut ist
//! Gerechnet wird nur der **Zusatz**, den die Färbung erzeugt, und zum unveränderten Signal
//! addiert. Solange die Kennlinie im linearen Teil bleibt, ist der Zusatz genau 0: „Dezent“
//! ist bis kurz unter die Vollaussteuerung Bit für Bit das Eingangssignal.
//!
//! * **Sättiger** (beide Modi): Fluss-Filter (Höhen abgesenkt), Knie-Clipper mit versetztem
//!   Arbeitspunkt (trifft eine Polarität früher: gerade und ungerade Harmonische), das
//!   umgekehrte Filter. Vierfach überabgetastet (elliptische Polyphasen-Halbbänder,
//!   [`crate::bausteine::ueberabtastung`]) mit ADAA erster Ordnung
//!   ([`crate::bausteine::saettigung::Adaa1`]) auf der Differenz „Kennlinie minus Gerade“.
//! * **Warm** zusätzlich: Quadrat des Signals (2. Harmonische), davor ein Tiefen-Shelf von
//!   +3 dB, dahinter ein Hochpass bei 5 Hz gegen den Gleichanteil; ebenfalls vierfach
//!   überabgetastet (ein Polynom zweiter Ordnung faltet dann nicht zurück). Dazu +0,55 dB.
//!
//! (A) Angenommen, nicht gemessen: die Eckfrequenzen der beiden Filter, das Knie. Die Zahlen
//! der Kennlinien sind an die Messpunkte oben angepasst (Abweichung einige dB).
//! Bewusst **nicht** nachgebaut: das Rauschen, die 3 Samples Latenz (hier 0; die Halbbänder
//! verzögern nur den Zusatz) und dass beim Vorbild einzelne Bänder früher sättigen als der
//! Ausgang.
//!
//! # Bekannte Grenze
//! Der Zusatz kommt um die Laufzeit der Halbbänder (rund 3 Samples) später als das trockene
//! Signal. Für Obertöne ist das belanglos. Begrenzt der Sättiger aber kräftig **in den Höhen**
//! (Ton über etwa 2 kHz, mehrere dB über der Vollaussteuerung), addiert sich der Anteil, der
//! den Grundton absenken soll, mit falscher Phase: gemessen bei 5 kHz und +6 dBFS +0,65 dB
//! statt −0,3 dB wie beim Vorbild. Ausweg: den trockenen Weg um 3 Samples verzögern und sie
//! als Latenz melden (so macht es das Vorbild); dann ändert der Wechsel von und zu „Sauber“
//! die Latenz.
use crate::bausteine::glaettung::Rampe;
use crate::bausteine::saettigung::{Adaa1, Kennlinie, KnieClip};
use crate::bausteine::ueberabtastung::{Hoch4, Runter4};
use osynth_modell::EqCharakter;
use std::f64::consts::PI;

/// Dauer der Blende beim Wechsel des Modus (aus und wieder ein)
pub const BLENDE_S: f64 = 0.005;
/// Fluss-Filter: Eckfrequenz in Hz, ab der der Sättiger die Höhen schwächer sieht (A)
pub const FLUSS_HZ: f64 = 3900.0;
/// Fluss-Filter: Die Absenkung endet bei `FLUSS_HZ · FLUSS_STUFE` (dort −12 dB) (A)
pub const FLUSS_STUFE: f64 = 4.0;
/// Warm: Pegel in dB (M)
pub const WARM_PEGEL_DB: f64 = 0.55;
/// Warm: Anteil des Quadrats; bei Vollaussteuerung liegt die 2. Harmonische bei −27,9 dBc (M).
/// Das Vorzeichen ist aus der gemessenen Phasenlage der 2. Harmonischen bestimmt (im Bass +83°
/// zum Grundton; mit positivem Anteil läge sie bei −105°).
pub const WARM_QUADRAT: f64 = -0.0749;
/// Warm: Das Signal vor dem Quadrat ist auf diesen Betrag begrenzt (Knie ab dem 0,8-fachen),
/// bis zur Vollaussteuerung also unberührt (A)
pub const WARM_QUADRAT_DECKE: f64 = 2.0;
const WARM_QUADRAT_KNIE: KnieClip = KnieClip { knie: 0.2 };
/// Warm: Tiefen-Shelf vor dem Quadrat, Pol und Nullstelle in Hz (+3 dB im Bass) (M/A)
pub const WARM_BASS_HZ: (f64, f64) = (300.0, 424.264_068_711_928_5);
/// Warm: Hochpass hinter dem Quadrat in Hz (M)
pub const WARM_HOCHPASS_HZ: f64 = 5.0;

/// Knie-Clipper mit versetztem Arbeitspunkt, als Differenz zur Geraden:
/// `h(v) = T·clip((v + b)/T) − T·clip(b/T) − v`. Im linearen Teil genau 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Saettiger {
    /// Decke `T`
    pub decke: f64,
    /// halbe Breite des Knies, Anteil der Decke
    pub knie: f64,
    /// Versatz `b` des Arbeitspunkts
    pub versatz: f64,
}

impl Saettiger {
    /// (M) An „Subtle“ angepasst: Die positive Halbwelle wird ab 0,967 fast hart begrenzt, die
    /// negative ab 1,10.
    pub const DEZENT: Saettiger = Saettiger { decke: 1.0346, knie: 0.002, versatz: 0.0657 };
    /// (M) An „Warm“ angepasst: Knie ab 1,02 bzw. 1,82.
    pub const WARM: Saettiger = Saettiger { decke: 1.7131, knie: 0.1715, versatz: 0.4023 };

    /// Bis zu diesem Betrag ist die Kennlinie auf beiden Seiten sicher linear.
    pub fn linear_bis(&self) -> f64 {
        (self.decke * (1.0 - self.knie) - self.versatz.abs()) * (1.0 - 1e-9)
    }
}

impl Kennlinie for Saettiger {
    #[inline]
    fn f(&self, v: f64) -> f64 {
        let (t, clip) = (self.decke, KnieClip { knie: self.knie });
        let u = (v + self.versatz) / t;
        if u.abs() <= 1.0 - self.knie {
            return 0.0;
        }
        t * clip.f(u) - t * clip.f(self.versatz / t) - v
    }

    #[inline]
    fn f0(&self, v: f64) -> f64 {
        let (t, clip) = (self.decke, KnieClip { knie: self.knie });
        let u = (v + self.versatz) / t;
        if u.abs() <= 1.0 - self.knie {
            return 0.0;
        }
        let u0 = self.versatz / t;
        t * t * (clip.f0(u) - clip.f0(u0)) - t * clip.f(u0) * v - 0.5 * v * v
    }
}

/// Filter erster Ordnung `(1 + s/ωz) / (1 + s/ωp) · pegel` und sein Kehrwert.
#[derive(Clone, Copy, Debug)]
struct Glied {
    b0: f64,
    b1: f64,
    a1: f64,
}

impl Glied {
    fn neu(pol_hz: f64, null_hz: f64, pegel: f64, abtastrate: f64) -> Glied {
        // bilinear, jede Ecke für sich vorverzerrt
        let ecke = |hz: f64| 1.0 / (PI * hz.min(0.49 * abtastrate) / abtastrate).tan();
        let (cz, cp) = (ecke(null_hz), ecke(pol_hz));
        Glied { b0: pegel * (1.0 + cz) / (1.0 + cp), b1: pegel * (1.0 - cz) / (1.0 + cp), a1: (1.0 - cp) / (1.0 + cp) }
    }

    /// Zustand: (letzter Eingang, letzter Ausgang)
    #[inline]
    fn vor(&self, z: &mut (f64, f64), x: f64) -> f64 {
        let y = self.b0 * x + self.b1 * z.0 - self.a1 * z.1;
        *z = (x, y);
        y
    }

    /// der genaue Kehrwert von [`Glied::vor`]
    #[inline]
    fn zurueck(&self, z: &mut (f64, f64), x: f64) -> f64 {
        let y = (x + self.a1 * z.0 - self.b1 * z.1) / self.b0;
        *z = (x, y);
        y
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Kanal {
    fluss: (f64, f64),
    rueck: (f64, f64),
    hoch: Hoch4,
    runter: Runter4,
    adaa: Adaa1,
    bass: (f64, f64),
    hoch2: Hoch4,
    runter2: Runter4,
    /// Hochpass hinter dem Quadrat: (letzter Eingang, letzter Ausgang)
    dc: (f64, f64),
}

/// Die Färbungsstufe für zwei Kanäle.
pub struct Charakter {
    /// Modus, der gerade rechnet
    art: EqCharakter,
    /// gewünschter Modus
    ziel: EqCharakter,
    /// Anteil des Zusatzes 0 … 1 (Blende beim Wechsel), je Sample
    mix: Rampe,
    fluss: Glied,
    bass: Glied,
    dc_r: f64,
    kanaele: [Kanal; 2],
}

impl Charakter {
    pub fn neu(abtastrate: f64) -> Charakter {
        Charakter {
            art: EqCharakter::Sauber,
            ziel: EqCharakter::Sauber,
            mix: Rampe::neu(0.0, BLENDE_S, abtastrate),
            fluss: Glied::neu(FLUSS_HZ, FLUSS_HZ * FLUSS_STUFE, 1.0, abtastrate),
            bass: Glied::neu(WARM_BASS_HZ.0, WARM_BASS_HZ.1, WARM_BASS_HZ.1 / WARM_BASS_HZ.0, abtastrate),
            dc_r: 1.0 - 2.0 * PI * WARM_HOCHPASS_HZ / abtastrate,
            kanaele: [Kanal::default(); 2],
        }
    }

    /// Gewünschten Modus setzen; die Stufe blendet knackfrei um.
    pub fn ziel(&mut self, art: EqCharakter) {
        self.ziel = art;
    }

    /// Sofort im gewünschten Modus, ohne Blende.
    pub fn einrasten(&mut self) {
        self.art = self.ziel;
        self.mix.setzen(if self.art == EqCharakter::Sauber { 0.0 } else { 1.0 });
        self.zuruecksetzen();
    }

    pub fn zuruecksetzen(&mut self) {
        self.kanaele = [Kanal::default(); 2];
    }

    /// Tut die Stufe gar nichts (Modus „Sauber“, keine Blende läuft)?
    #[inline]
    pub fn ruht(&self) -> bool {
        self.art == EqCharakter::Sauber && self.ziel == EqCharakter::Sauber && self.mix.wert() == 0.0 && !self.mix.laeuft()
    }

    /// Zwei Kanäle an Ort und Stelle rechnen.
    pub fn rechnen(&mut self, l: &mut [f64], r: &mut [f64]) {
        if self.ruht() {
            return;
        }
        let n = l.len().min(r.len());
        for i in 0..n {
            // Wechsel des Modus: ausblenden, umschalten, einblenden
            if self.art != self.ziel {
                self.mix.ziel(0.0);
                if self.mix.wert() == 0.0 && !self.mix.laeuft() {
                    self.art = self.ziel;
                    self.zuruecksetzen();
                }
            } else {
                self.mix.ziel(if self.art == EqCharakter::Sauber { 0.0 } else { 1.0 });
            }
            let m = self.mix.weiter();
            if self.art == EqCharakter::Sauber {
                continue;
            }
            let warm = self.art == EqCharakter::Warm;
            let kenn = if warm { Saettiger::WARM } else { Saettiger::DEZENT };
            let pegel = if warm { 10f64.powf(WARM_PEGEL_DB / 20.0) } else { 1.0 };
            for (kanal, x) in self.kanaele.iter_mut().zip([&mut l[i], &mut r[i]]) {
                let xg = *x * pegel;
                // Sättiger: nur die Differenz zur Geraden, vierfach überabgetastet
                let v = self.fluss.vor(&mut kanal.fluss, xg);
                let mut z = kanal.hoch.schritt(v);
                for w in &mut z {
                    *w = kanal.adaa.schritt(&kenn, *w);
                }
                let mut y = xg + self.fluss.zurueck(&mut kanal.rueck, kanal.runter.schritt(z));
                if warm {
                    // zweite Harmonische: Quadrat des Signals mit angehobenem Bass
                    let mut q = kanal.hoch2.schritt(self.bass.vor(&mut kanal.bass, xg));
                    for w in &mut q {
                        // (A) über der Vollaussteuerung begrenzt, damit die 2. Harmonische dort
                        // nicht weiter mit dem Pegel wächst (am Vorbild bleibt sie bei −20 … −26 dBc)
                        let b = WARM_QUADRAT_DECKE * WARM_QUADRAT_KNIE.f(*w / WARM_QUADRAT_DECKE);
                        *w = WARM_QUADRAT * b * b;
                    }
                    let q = kanal.runter2.schritt(q);
                    let aus = q - kanal.dc.0 + self.dc_r * kanal.dc.1;
                    kanal.dc = (q, aus);
                    y += aus;
                }
                *x += (y - *x) * m;
            }
        }
        // winzige Zustände der Halbbänder nicht ewig ausklingen lassen
        for kanal in &mut self.kanaele {
            kanal.hoch.beruhigen();
            kanal.runter.beruhigen();
            kanal.hoch2.beruhigen();
            kanal.runter2.beruhigen();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saettiger_ist_im_linearen_teil_genau_null_und_stetig() {
        for s in [Saettiger::DEZENT, Saettiger::WARM] {
            let g = s.linear_bis();
            assert!(g > 0.9 && g < 1.1, "{g}");
            for i in -1000..=1000 {
                let v = g * i as f64 / 1000.0;
                assert_eq!((s.f(v), s.f0(v)), (0.0, 0.0), "{v}");
            }
            // stetig, begrenzt, Stammfunktion passt zur Kennlinie
            let mut vor = (s.f(-6.0), s.f0(-6.0));
            let d = 1e-4;
            for i in 1..=120_000 {
                let v = -6.0 + d * i as f64;
                let jetzt = (s.f(v), s.f0(v));
                assert!((jetzt.0 - vor.0).abs() < 2.0 * d, "Sprung der Kennlinie bei {v}");
                assert!(((jetzt.1 - vor.1) / d - 0.5 * (jetzt.0 + vor.0)).abs() < 1e-6, "Stammfunktion bei {v}");
                vor = jetzt;
            }
            // weit über der Decke: Ausgang = Decke − Versatz, also h = Decke − Arbeitspunkt − v
            let oben = s.f(50.0) + 50.0;
            assert!(oben > 0.9 && oben < s.decke, "{oben}");
            assert!(s.f(-50.0) - 50.0 < -oben, "die andere Polarität reicht weiter");
        }
    }

    #[test]
    fn glied_und_kehrwert_heben_sich_auf() {
        let g = Glied::neu(FLUSS_HZ, FLUSS_HZ * FLUSS_STUFE, 1.0, 48_000.0);
        let (mut a, mut b) = ((0.0, 0.0), (0.0, 0.0));
        let mut zustand = 1u64;
        for _ in 0..5000 {
            zustand = zustand.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let x = (zustand >> 11) as f64 / (1u64 << 52) as f64 - 1.0;
            let y = g.zurueck(&mut b, g.vor(&mut a, x));
            assert!((y - x).abs() < 1e-12);
        }
        // Gleichanteil 1, Höhen −12 dB
        assert!(((g.b0 + g.b1) / (1.0 + g.a1) - 1.0).abs() < 1e-12);
        let hoehen = ((g.b0 - g.b1) / (1.0 - g.a1)).abs();
        assert!(hoehen > 0.1 && hoehen < 0.3, "{hoehen}");
    }
}
