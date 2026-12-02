//! Klangfärbung des Kanal-EQ (OSY-59): „Sauber“, „Dezent“, „Warm“
//! ([`osynth_modell::EqCharakter`]; die Vorbilder heißen Clean, Subtle, Warm).
//!
//! # Was am Vorbild gemessen ist (M)
//! Obertöne bei 50, 100, 1000 und 5000 Hz, −36 … 0 dBFS, ohne Band und mit Bändern
//! (`docs/messungen/messplatz/q1-eq-filter-phase/bericht.md`):
//!
//! * **Clean:** nichts (Klirr unter −170 dB), Latenz 0.
//! * **Subtle:** bis −6 dBFS nichts Messbares (unter −110 dBc). Bei 0 dBFS im Bass (50 und
//!   100 Hz) setzen 2. bis 5. Harmonische gemeinsam bei rund −45 dBc ein, bei 1 kHz erst bei
//!   −92 dBc, bei 5 kHz gar nicht; mit +6 dBFS bei 5 kHz dann −33 dBc. Gerade und ungerade etwa
//!   gleich stark. Das ist eine Begrenzung, die fast erst an der Vollaussteuerung greift, eine
//!   Polarität früher trifft als die andere und den Bass eher als die Höhen (wie der Kern
//!   eines Übertragers, dessen Fluss mit fallender Frequenz steigt).
//! * **Warm:** eine 2. Harmonische, die genau mit dem Pegel wächst (bei 1 kHz −27,9 dBc bei
//!   0 dBFS, −39,9 dBc bei −12 dBFS), unter 100 Hz 6 dB stärker; dazu +0,55 dB Pegel, ein
//!   Hochpass bei 5 Hz und dieselbe Art Begrenzung, aber erst deutlich über 0 dBFS.
//! * Subtle und Warm melden **3 Samples Latenz**, und das ganze Signal läuft dort durch die
//!   Filter der Überabtastung: Die Phase dreht zu den Höhen hin weg (gegen 3 Samples −14° bei
//!   10 kHz, −188° bei 20 kHz), der Betrag bleibt flach. Beide rauschen (rund −105 dBFS).
//!
//! # Was hier gebaut ist
//! Wie beim Vorbild läuft in „Dezent“ und „Warm“ das **ganze Signal** vierfach überabgetastet
//! durch die Stufe, und sie meldet [`osynth_modell::EQ_CHARAKTER_LATENZ`] = 3 Samples:
//!
//! * **Überabtastung:** elliptische Polyphasen-Halbbänder ([`crate::bausteine::ueberabtastung`]),
//!   so entworfen, dass der Rundweg bei tiefen Frequenzen 2,9 Samples braucht (3,0 bei 5 kHz,
//!   3,4 bei 10 kHz; [`halbbaender`]) bei über 100 dB Sperrdämpfung.
//! * **Sättiger** (beide Modi): Fluss-Filter (Bass um 3 bzw. 6 dB angehoben), Knie-Clipper mit versetztem
//!   Arbeitspunkt (trifft eine Polarität früher: gerade und ungerade Harmonische), das
//!   umgekehrte Filter. ADAA erster Ordnung ([`crate::bausteine::saettigung::Adaa1`]) auf der
//!   Differenz „Kennlinie minus Gerade“: Unter dem Knie ist sie genau 0, die Stufe ist dort
//!   linear.
//! * **Warm** zusätzlich: Quadrat des Signals (2. Harmonische), davor ein Tiefen-Shelf von
//!   +3 dB, dahinter ein Hochpass bei 5 Hz gegen den Gleichanteil; durch dieselben Halbbänder,
//!   also zeitgleich. Dazu +0,55 dB.
//!
//! „Sauber“ hat keine Stufe und keine Latenz. Ob ein Gerät färbt, steht deshalb für seine
//! Lebensdauer fest ([`Charakter::einrichten`]); der Wechsel von und zu „Sauber“ ändert die
//! Latenz, und die Engine baut den Graphen neu. Zwischen „Dezent“ und „Warm“ gleitet die Stufe
//! im Lauf.
//!
//! (A) Angenommen, nicht gemessen: die Eckfrequenzen der beiden Filter. Die Kennlinien sind an
//! eine Pegelreihe des Vorbilds in 1-dB-Schritten angepasst (zweiter Messlauf); in den Höhen
//! setzt die Sättigung des Vorbilds 1 dB (5 kHz) bis 2 dB (10 kHz) später ein als hier.
//! Bewusst **nicht** nachgebaut: das Rauschen und dass beim Vorbild einzelne Bänder früher
//! sättigen als der Ausgang.
use crate::bausteine::glaettung::Rampe;
use crate::bausteine::saettigung::{Adaa1, Kennlinie, KnieClip};
use crate::bausteine::ueberabtastung::{Halbband, Hoch2, Runter2};
use osynth_modell::EqCharakter;
use std::f64::consts::PI;

/// Zeit, in der die Stufe zwischen „Dezent“ und „Warm“ gleitet
pub const BLENDE_S: f64 = 0.010;
/// Fluss-Filter: Unter dieser Frequenz in Hz sieht der Sättiger den Bass stärker (A; am Vorbild
/// liegt die Ecke zwischen 100 Hz und 1 kHz)
pub const FLUSS_HZ: f64 = 250.0;
/// Fluss-Filter: Anhebung des Basses vor dem Sättiger in dB, „Dezent“ und „Warm“. (M) Um so
/// viel früher setzt die Sättigung des Vorbilds bei 50 und 100 Hz ein als bei 1 kHz.
pub const FLUSS_DB: [f64; 2] = [3.0, 6.0];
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

/// Die beiden Halbbänder der Stufe (1× ↔ 2× und 2× ↔ 4×). Gewählt, damit der Rundweg die
/// gemeldeten 3 Samples trifft: 2,90 Samples bei tiefen Frequenzen, 3,02 bei 5 kHz, 3,44 bei
/// 10 kHz, 7,3 bei 20 kHz (48 kHz Abtastrate), Sperrdämpfung 106 und 134 dB, Durchlass flach
/// bis 20 kHz (−0,0001 dB). Die Halbbänder der anderen Geräte
/// ([`Halbband::stufe1`]) brauchen 4,3 Samples.
pub fn halbbaender() -> (Halbband, Halbband) {
    (Halbband::neu(4, 0.1), Halbband::neu(4, 0.25))
}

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
    /// (M) An „Subtle“ angepasst (Pegelreihe −9 … 0 dBFS in 1-dB-Schritten bei 50 Hz bis 10 kHz,
    /// mit und ohne +6 dB davor): weites Knie, positive Halbwelle ab 1,06, negative ab 1,31.
    /// Pegel des Grundtons auf 0,3 dB, 2. und 3. Harmonische auf rund 3 dB wie das Vorbild.
    pub const DEZENT: Saettiger = Saettiger { decke: 1.8254, knie: 0.3501, versatz: 0.1226 };
    /// (M) An „Warm“ angepasst (dieselbe Pegelreihe): Knie ab 1,86 bzw. 3,57.
    pub const WARM: Saettiger = Saettiger { decke: 3.4332, knie: 0.2093, versatz: 0.8529 };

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

/// Vierfache Überabtastung hin und zurück mit den Halbbändern der Stufe.
#[derive(Clone, Copy, Debug)]
struct Vierfach {
    hoch_a: Hoch2,
    hoch_b: Hoch2,
    runter_b: Runter2,
    runter_a: Runter2,
}

impl Vierfach {
    fn neu() -> Vierfach {
        let (a, b) = halbbaender();
        Vierfach { hoch_a: Hoch2::neu(a), hoch_b: Hoch2::neu(b), runter_b: Runter2::neu(b), runter_a: Runter2::neu(a) }
    }

    #[inline(always)]
    fn hoch(&mut self, x: f64) -> [f64; 4] {
        let [u0, u1] = self.hoch_a.schritt(x);
        let [v0, v1] = self.hoch_b.schritt(u0);
        let [v2, v3] = self.hoch_b.schritt(u1);
        [v0, v1, v2, v3]
    }

    #[inline(always)]
    fn runter(&mut self, x: [f64; 4]) -> f64 {
        let u0 = self.runter_b.schritt([x[0], x[1]]);
        let u1 = self.runter_b.schritt([x[2], x[3]]);
        self.runter_a.schritt([u0, u1])
    }

    fn beruhigen(&mut self) {
        self.hoch_a.beruhigen();
        self.hoch_b.beruhigen();
        self.runter_b.beruhigen();
        self.runter_a.beruhigen();
    }
}

#[derive(Clone, Copy, Debug)]
struct Kanal {
    fluss: (f64, f64),
    rueck: (f64, f64),
    haupt: Vierfach,
    adaa_dezent: Adaa1,
    adaa_warm: Adaa1,
    bass: (f64, f64),
    quadrat: Vierfach,
    /// Hochpass hinter dem Quadrat: (letzter Eingang, letzter Ausgang)
    dc: (f64, f64),
}

impl Kanal {
    fn neu() -> Kanal {
        Kanal {
            fluss: (0.0, 0.0),
            rueck: (0.0, 0.0),
            haupt: Vierfach::neu(),
            adaa_dezent: Adaa1::default(),
            adaa_warm: Adaa1::default(),
            bass: (0.0, 0.0),
            quadrat: Vierfach::neu(),
            dc: (0.0, 0.0),
        }
    }
}

/// Die Färbungsstufe für zwei Kanäle.
pub struct Charakter {
    /// Das Gerät färbt („Dezent“ oder „Warm“); steht nach [`Charakter::einrichten`] fest
    aktiv: bool,
    /// 0 = „Dezent“, 1 = „Warm“; gleitet beim Umschalten, je Sample
    warm: Rampe,
    /// Fluss-Filter für „Dezent“ und „Warm“; beim Gleiten zwischen beiden gemischt
    fluss: [Glied; 2],
    bass: Glied,
    dc_r: f64,
    kanaele: [Kanal; 2],
}

impl Charakter {
    pub fn neu(abtastrate: f64) -> Charakter {
        Charakter {
            aktiv: false,
            warm: Rampe::neu(0.0, BLENDE_S, abtastrate),
            fluss: FLUSS_DB.map(|db| {
                let pegel = 10f64.powf(db / 20.0);
                Glied::neu(FLUSS_HZ, FLUSS_HZ * pegel, pegel, abtastrate)
            }),
            bass: Glied::neu(WARM_BASS_HZ.0, WARM_BASS_HZ.1, WARM_BASS_HZ.1 / WARM_BASS_HZ.0, abtastrate),
            dc_r: 1.0 - 2.0 * PI * WARM_HOCHPASS_HZ / abtastrate,
            kanaele: [Kanal::neu(); 2],
        }
    }

    /// Einmal vor dem ersten Block: Färbt dieses Gerät? Danach steht es (und die Latenz) fest.
    pub fn einrichten(&mut self, art: EqCharakter) {
        self.aktiv = art != EqCharakter::Sauber;
        self.warm.setzen(if art == EqCharakter::Warm { 1.0 } else { 0.0 });
    }

    /// Gewünschten Modus setzen. Zwischen „Dezent“ und „Warm“ gleitet die Stufe; den Wechsel
    /// von und zu „Sauber“ nimmt ein laufendes Gerät nicht an (er ändert die Latenz).
    pub fn ziel(&mut self, art: EqCharakter) {
        if self.aktiv && art != EqCharakter::Sauber {
            self.warm.ziel(if art == EqCharakter::Warm { 1.0 } else { 0.0 });
        }
    }

    /// Sofort im gewünschten Modus, ohne Gleiten.
    pub fn einrasten(&mut self) {
        self.warm.einrasten();
        self.zuruecksetzen();
    }

    pub fn zuruecksetzen(&mut self) {
        self.kanaele = [Kanal::neu(); 2];
    }

    /// Latenz der Stufe in Samples.
    pub fn latenz(&self) -> usize {
        if self.aktiv { osynth_modell::EQ_CHARAKTER_LATENZ } else { 0 }
    }

    /// Tut die Stufe gar nichts (Gerät im Modus „Sauber“)?
    #[inline]
    pub fn ruht(&self) -> bool {
        !self.aktiv
    }

    /// Zwei Kanäle an Ort und Stelle rechnen.
    pub fn rechnen(&mut self, l: &mut [f64], r: &mut [f64]) {
        if !self.aktiv {
            return;
        }
        let n = l.len().min(r.len());
        let warm_pegel = 10f64.powf(WARM_PEGEL_DB / 20.0);
        for i in 0..n {
            let w = self.warm.weiter();
            let pegel = 1.0 + (warm_pegel - 1.0) * w;
            // Fluss-Filter des Modus; beim Gleiten die Koeffizienten gemischt (hin und zurück
            // dieselben, also weiter genau Kehrwerte)
            let [d, wm] = self.fluss;
            let fluss = if w == 0.0 {
                d
            } else if w == 1.0 {
                wm
            } else {
                Glied { b0: d.b0 + (wm.b0 - d.b0) * w, b1: d.b1 + (wm.b1 - d.b1) * w, a1: d.a1 + (wm.a1 - d.a1) * w }
            };
            for (kanal, x) in self.kanaele.iter_mut().zip([&mut l[i], &mut r[i]]) {
                let xg = *x * pegel;
                // Sättiger: das ganze Signal vierfach überabgetastet; ADAA nur auf der
                // Differenz zur Geraden (unter dem Knie genau 0)
                let v = fluss.vor(&mut kanal.fluss, xg);
                let mut z = kanal.haupt.hoch(v);
                for s in &mut z {
                    let dezent = if w < 1.0 { kanal.adaa_dezent.schritt(&Saettiger::DEZENT, *s) } else { 0.0 };
                    let warm = if w > 0.0 { kanal.adaa_warm.schritt(&Saettiger::WARM, *s) } else { 0.0 };
                    *s += dezent + (warm - dezent) * w;
                }
                let mut y = fluss.zurueck(&mut kanal.rueck, kanal.haupt.runter(z));
                if w > 0.0 {
                    // zweite Harmonische: Quadrat des Signals mit angehobenem Bass
                    let mut q = kanal.quadrat.hoch(self.bass.vor(&mut kanal.bass, xg));
                    for s in &mut q {
                        // (A) über der Vollaussteuerung begrenzt, damit die 2. Harmonische dort
                        // nicht weiter mit dem Pegel wächst (am Vorbild bleibt sie bei −20 … −26 dBc)
                        let b = WARM_QUADRAT_DECKE * WARM_QUADRAT_KNIE.f(*s / WARM_QUADRAT_DECKE);
                        *s = WARM_QUADRAT * b * b;
                    }
                    let q = kanal.quadrat.runter(q);
                    let aus = q - kanal.dc.0 + self.dc_r * kanal.dc.1;
                    kanal.dc = (q, aus);
                    y += aus * w;
                }
                *x = y;
            }
        }
        // winzige Zustände der Halbbänder nicht ewig ausklingen lassen
        for kanal in &mut self.kanaele {
            kanal.haupt.beruhigen();
            kanal.quadrat.beruhigen();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bausteine::ueberabtastung::gruppenlaufzeit_iir;

    #[test]
    fn saettiger_ist_im_linearen_teil_genau_null_und_stetig() {
        for s in [Saettiger::DEZENT, Saettiger::WARM] {
            let g = s.linear_bis();
            assert!(g > 0.9 && g < 2.0, "{g}");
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
        let g = Glied::neu(FLUSS_HZ, FLUSS_HZ * 2.0, 2.0, 48_000.0);
        let (mut a, mut b) = ((0.0, 0.0), (0.0, 0.0));
        let mut zustand = 1u64;
        for _ in 0..5000 {
            zustand = zustand.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let x = (zustand >> 11) as f64 / (1u64 << 52) as f64 - 1.0;
            let y = g.zurueck(&mut b, g.vor(&mut a, x));
            assert!((y - x).abs() < 1e-12);
        }
        // Bass um den Faktor 2 angehoben, Höhen unberührt
        assert!(((g.b0 + g.b1) / (1.0 + g.a1) - 2.0).abs() < 1e-12);
        let hoehen = ((g.b0 - g.b1) / (1.0 - g.a1)).abs();
        assert!((hoehen - 1.0).abs() < 0.01, "{hoehen}");
    }

    #[test]
    fn rundweg_der_halbbaender_braucht_die_gemeldeten_drei_samples() {
        // Laufzeit des Rundwegs 1× → 4× → 1× in Samples der Basisrate (wie
        // `ueberabtastung::laufzeit_rundweg_4x`, mit den Halbbändern dieser Stufe)
        let (a, b) = halbbaender();
        let laufzeit = |f: f64| (2.0 * gruppenlaufzeit_iir(&a, f / 2.0) - 1.0) / 2.0 + (2.0 * gruppenlaufzeit_iir(&b, f / 4.0) - 1.0) / 4.0;
        let soll = osynth_modell::EQ_CHARAKTER_LATENZ as f64;
        for (hz, grenze) in [(20.0, 0.15), (1000.0, 0.15), (5000.0, 0.15), (10_000.0, 0.5)] {
            let lz = laufzeit(hz / 48_000.0);
            assert!((lz - soll).abs() < grenze, "{hz} Hz: {lz:.3} Samples");
        }
        // Sperrdämpfung über 100 dB, Durchlass flach
        assert!(a.betrag_db(0.25 + 0.05 + 0.002) < -100.0 && b.betrag_db(0.25 + 0.125 + 0.002) < -100.0);
        assert!(a.betrag_db(20_000.0 / 96_000.0).abs() < 0.001);
    }
}
