//! Filterbausteine der Multiband-Dynamik: Abschnitt zweiter Ordnung, Kanten, das dynamische
//! Bandfilter des Modus „Dynamisch“ und das Hilbert-Paar des Detektors.
//!
//! ## Kanten
//! Eine Bandgrenze hat eine Flanke von 6 … 48 dB je Oktave, stufenlos (`m = Flanke / 6`). Am
//! Vorbild gemessen (M): Im Modus „Linear“ gilt das Gewicht `1 / (1 + (f/fc)^m)` für jedes
//! `m`, auch ein gebrochenes. Im Modus „Minimal“ ist eine Kante eine Linkwitz-Riley-Weiche
//! (zwei Butterworth-Filter der Ordnung `m/2` hintereinander, Tief- und Hochpass in Phase,
//! Summe ein Allpass); die gibt es nur für gerades `m`, und das Vorbild rechnet dort in Stufen
//! von 12 dB/Okt ([`Kante::weichen_m`]). Unter 9 dB/Okt ist es die Weiche erster Ordnung,
//! deren Summe 1 ist (M: keine Phasendrehung).
//!
//! ## Das dynamische Bandfilter ([`Bandfaktor`])
//! Im Modus „Dynamisch“ wird das Signal nicht aufgeteilt. Jedes Band ist ein minimalphasiges
//! Filter aus zwei Stufen (untere Kante 1 → Plateau, obere Plateau → 1), dessen Pole mit dem
//! Gain nach außen wandern, damit die Bandmitte den Wert einer Weiche hat. Aufbau und Regeln
//! sind am Vorbild gemessen und stehen bei [`Bandfaktor`] und der Tabelle `STUETZEN`. Bei Gain 1 ist
//! Zähler gleich Nenner: Das Filter ist exakt neutral in Betrag und Phase.
use std::f64::consts::PI;

/// Höchstzahl Abschnitte je Kante (48 dB/Okt: zwei Butterworth-Paare doppelt; 42: drei Paare
/// und ein reeller Pol)
pub const MAX_JE_KANTE: usize = 4;
/// Höchstzahl Abschnitte eines Bandfilters (beide Kanten)
pub const MAX_ABSCHNITTE: usize = 2 * MAX_JE_KANTE;

/// Koeffizienten eines Abschnitts zweiter Ordnung in der Form des analogen Prototyps:
/// `H = (ch·s² + cb·s + cl) / (s² + k·s + 1)`, `s = j·tan(ω/2) / g`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Koeff {
    pub g: f64,
    pub k: f64,
    pub ch: f64,
    pub cb: f64,
    pub cl: f64,
}

impl Koeff {
    pub const DURCHLASS: Koeff = Koeff { g: 1.0, k: 2.0, ch: 1.0, cb: 2.0, cl: 1.0 };

    /// Komplexe Antwort `(re, im)` bei `f` Hz.
    pub fn antwort(&self, f: f64, abtastrate: f64) -> (f64, f64) {
        let x = (PI * f / abtastrate).tan() / self.g;
        let (zr, zi) = (self.cl - self.ch * x * x, self.cb * x);
        let (nr, ni) = (1.0 - x * x, self.k * x);
        let n2 = nr * nr + ni * ni;
        ((zr * nr + zi * ni) / n2, (zi * nr - zr * ni) / n2)
    }
}

/// Vorverzerrte Eckfrequenz `tan(π f / fs)`, sicher unter Nyquist.
#[inline]
pub fn g_von(f: f64, abtastrate: f64) -> f64 {
    (PI * f.clamp(1.0, 0.49 * abtastrate) / abtastrate).tan()
}

/// Abschnitt zweiter Ordnung für einen Kanal: Zustandsvariablenfilter mit Trapez-Integratoren
/// (Zavalishin, Simper) in `f64`. Die Koeffizienten gleiten linear zum Ziel; die Struktur bleibt
/// dabei stabil (B: Wishnick, DAFx 2014).
#[derive(Clone, Copy, Debug)]
pub struct Svf {
    c: Koeff,
    ziel_c: Koeff,
    d: Koeff,
    rest: u32,
    a1: f64,
    a2: f64,
    a3: f64,
    m1: f64,
    m2: f64,
    nr_ok: bool,
    s1: f64,
    s2: f64,
}

impl Default for Svf {
    fn default() -> Self {
        Svf::neu()
    }
}

impl Svf {
    pub fn neu() -> Svf {
        let mut s = Svf {
            c: Koeff::DURCHLASS,
            ziel_c: Koeff::DURCHLASS,
            d: Koeff::DURCHLASS,
            rest: 0,
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            m1: 0.0,
            m2: 0.0,
            nr_ok: true,
            s1: 0.0,
            s2: 0.0,
        };
        s.pole();
        s
    }

    #[inline(always)]
    fn pole(&mut self) {
        self.a1 = 1.0 / (1.0 + self.c.g * (self.c.g + self.c.k));
        self.a2 = self.c.g * self.a1;
        self.a3 = self.c.g * self.a2;
        self.m1 = self.c.cb - self.c.ch * self.c.k;
        self.m2 = self.c.cl - self.c.ch;
    }

    #[inline(always)]
    fn pole_nr(&mut self) {
        let nenner = 1.0 + self.c.g * (self.c.g + self.c.k);
        // Ein Newton-Raphson-Schritt auf a1 = 1/nenner (streng positiv, <= 1/nenner, Fehler < 1e-8)
        self.a1 *= 2.0 - nenner * self.a1;
        self.a2 = self.c.g * self.a1;
        self.a3 = self.c.g * self.a2;
        self.m1 = self.c.cb - self.c.ch * self.c.k;
        self.m2 = self.c.cl - self.c.ch;
    }

    /// Koeffizienten sofort setzen, Zustand bleibt.
    pub fn setzen(&mut self, c: &Koeff) {
        self.c = *c;
        self.ziel_c = *c;
        self.rest = 0;
        self.pole();
    }

    /// In `schritte` Samples linear zu `c` gleiten.
    #[inline]
    pub fn ziel(&mut self, c: &Koeff, schritte: u32) {
        if schritte == 0 || *c == self.c {
            self.setzen(c);
            return;
        }
        let n = schritte as f64;
        self.ziel_c = *c;
        self.d = Koeff { g: (c.g - self.c.g) / n, k: (c.k - self.c.k) / n, ch: (c.ch - self.c.ch) / n, cb: (c.cb - self.c.cb) / n, cl: (c.cl - self.c.cl) / n };
        let d0 = 1.0 + self.c.g * (self.c.g + self.c.k);
        let d1 = 1.0 + c.g * (c.g + c.k);
        self.nr_ok = (d1 - d0).abs() < 1.0e-2 * n * d0.min(d1);
        self.rest = schritte;
    }

    pub fn zuruecksetzen(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }

    pub fn koeff(&self) -> &Koeff {
        &self.c
    }

    #[inline(always)]
    pub fn schritt(&mut self, x: f64) -> f64 {
        if self.rest > 0 {
            self.rest -= 1;
            if self.rest == 0 {
                self.c = self.ziel_c;
                self.pole();
            } else {
                let d = self.d;
                self.c.ch += d.ch;
                self.c.cb += d.cb;
                self.c.cl += d.cl;
                if d.g != 0.0 || d.k != 0.0 {
                    self.c.g += d.g;
                    self.c.k += d.k;
                    if self.nr_ok {
                        self.pole_nr();
                    } else {
                        self.pole();
                    }
                } else {
                    self.m1 = self.c.cb - self.c.ch * self.c.k;
                    self.m2 = self.c.cl - self.c.ch;
                }
            }
        }
        let v3 = x - self.s2;
        let v1 = self.a1 * self.s1 + self.a2 * v3;
        let v2 = self.s2 + self.a2 * self.s1 + self.a3 * v3;
        self.s1 = 2.0 * v1 - self.s1;
        self.s2 = 2.0 * v2 - self.s2;
        self.c.ch * x + self.m1 * v1 + self.m2 * v2
    }

    /// Zustand unendlich oder keine Zahl? (Selbstheilung)
    #[inline]
    pub fn kaputt(&self) -> bool {
        !(self.s1.is_finite() && self.s2.is_finite())
    }
}

/// Stereo-SVF mit einem gemeinsamen Koeffizientensatz für beide Kanäle (Detektor-Bandpass,
/// Frequenzweiche): teilt `pole()` / Koeffizienten-Glättung und vektorisiert L/R in SSE2.
#[derive(Clone, Copy, Debug)]
pub struct SvfStereo {
    c: Koeff,
    ziel_c: Koeff,
    d: Koeff,
    rest: u32,
    a1: f64,
    a2: f64,
    a3: f64,
    m1: f64,
    m2: f64,
    nr_ok: bool,
    s1: [f64; 2],
    s2: [f64; 2],
}

impl Default for SvfStereo {
    fn default() -> Self {
        SvfStereo::neu()
    }
}

impl SvfStereo {
    pub fn neu() -> SvfStereo {
        let mut s = SvfStereo {
            c: Koeff::DURCHLASS,
            ziel_c: Koeff::DURCHLASS,
            d: Koeff::DURCHLASS,
            rest: 0,
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            m1: 0.0,
            m2: 0.0,
            nr_ok: true,
            s1: [0.0; 2],
            s2: [0.0; 2],
        };
        s.pole();
        s
    }

    #[inline(always)]
    fn pole(&mut self) {
        self.a1 = 1.0 / (1.0 + self.c.g * (self.c.g + self.c.k));
        self.a2 = self.c.g * self.a1;
        self.a3 = self.c.g * self.a2;
        self.m1 = self.c.cb - self.c.ch * self.c.k;
        self.m2 = self.c.cl - self.c.ch;
    }

    #[inline(always)]
    fn pole_nr(&mut self) {
        let nenner = 1.0 + self.c.g * (self.c.g + self.c.k);
        self.a1 *= 2.0 - nenner * self.a1;
        self.a2 = self.c.g * self.a1;
        self.a3 = self.c.g * self.a2;
        self.m1 = self.c.cb - self.c.ch * self.c.k;
        self.m2 = self.c.cl - self.c.ch;
    }

    pub fn setzen(&mut self, c: &Koeff) {
        self.c = *c;
        self.ziel_c = *c;
        self.rest = 0;
        self.pole();
    }

    #[inline]
    pub fn ziel(&mut self, c: &Koeff, schritte: u32) {
        if schritte == 0 || *c == self.c {
            self.setzen(c);
            return;
        }
        let n = schritte as f64;
        self.ziel_c = *c;
        self.d = Koeff { g: (c.g - self.c.g) / n, k: (c.k - self.c.k) / n, ch: (c.ch - self.c.ch) / n, cb: (c.cb - self.c.cb) / n, cl: (c.cl - self.c.cl) / n };
        let d0 = 1.0 + self.c.g * (self.c.g + self.c.k);
        let d1 = 1.0 + c.g * (c.g + c.k);
        self.nr_ok = (d1 - d0).abs() < 1.0e-2 * n * d0.min(d1);
        self.rest = schritte;
    }

    pub fn zuruecksetzen(&mut self) {
        self.s1 = [0.0; 2];
        self.s2 = [0.0; 2];
    }

    #[inline]
    pub fn gleitet(&self) -> bool {
        self.rest > 0
    }

    #[inline]
    pub fn still(&self) -> bool {
        self.s1[0].abs() < 1.0e-18 && self.s1[1].abs() < 1.0e-18 && self.s2[0].abs() < 1.0e-18 && self.s2[1].abs() < 1.0e-18
    }

    #[inline]
    pub fn kaputt(&self) -> bool {
        !(self.s1[0].is_finite() && self.s1[1].is_finite() && self.s2[0].is_finite() && self.s2[1].is_finite())
    }

    #[inline(always)]
    pub fn schritt(&mut self, x: [f64; 2]) -> [f64; 2] {
        if self.rest > 0 {
            self.rest -= 1;
            if self.rest == 0 {
                self.c = self.ziel_c;
                self.pole();
            } else {
                let d = self.d;
                self.c.ch += d.ch;
                self.c.cb += d.cb;
                self.c.cl += d.cl;
                if d.g != 0.0 || d.k != 0.0 {
                    self.c.g += d.g;
                    self.c.k += d.k;
                    if self.nr_ok {
                        self.pole_nr();
                    } else {
                        self.pole();
                    }
                } else {
                    self.m1 = self.c.cb - self.c.ch * self.c.k;
                    self.m2 = self.c.cl - self.c.ch;
                }
            }
        }
        let v3_0 = x[0] - self.s2[0];
        let v3_1 = x[1] - self.s2[1];
        let v1_0 = self.a1 * self.s1[0] + self.a2 * v3_0;
        let v1_1 = self.a1 * self.s1[1] + self.a2 * v3_1;
        let v2_0 = self.s2[0] + self.a2 * self.s1[0] + self.a3 * v3_0;
        let v2_1 = self.s2[1] + self.a2 * self.s1[1] + self.a3 * v3_1;
        self.s1 = [2.0 * v1_0 - self.s1[0], 2.0 * v1_1 - self.s1[1]];
        self.s2 = [2.0 * v2_0 - self.s2[0], 2.0 * v2_1 - self.s2[1]];
        [
            self.c.ch * x[0] + self.m1 * v1_0 + self.m2 * v2_0,
            self.c.ch * x[1] + self.m1 * v1_1 + self.m2 * v2_1,
        ]
    }

    /// Blockweise Verarbeitung im Register (spart Zustands-Loads/Stores & Gleit-Verzweigung je Sample).
    #[inline]
    pub fn prozess_stueck(&mut self, buf: &mut [[f64; 2]]) {
        if self.rest == 0 {
            let (a1, a2, a3, m1, m2, ch) = (self.a1, self.a2, self.a3, self.m1, self.m2, self.c.ch);
            let (mut s10, mut s11) = (self.s1[0], self.s1[1]);
            let (mut s20, mut s21) = (self.s2[0], self.s2[1]);
            for x in buf.iter_mut() {
                let (x0, x1) = (x[0], x[1]);
                let (v30, v31) = (x0 - s20, x1 - s21);
                let (v10, v11) = (a1 * s10 + a2 * v30, a1 * s11 + a2 * v31);
                let (v20, v21) = (s20 + a2 * s10 + a3 * v30, s21 + a2 * s11 + a3 * v31);
                s10 = 2.0 * v10 - s10;
                s11 = 2.0 * v11 - s11;
                s20 = 2.0 * v20 - s20;
                s21 = 2.0 * v21 - s21;
                x[0] = ch * x0 + m1 * v10 + m2 * v20;
                x[1] = ch * x1 + m1 * v11 + m2 * v21;
            }
            self.s1 = [s10, s11];
            self.s2 = [s20, s21];
            return;
        }
        for x in buf.iter_mut() {
            *x = self.schritt(*x);
        }
    }

    /// Verschmolzene Kette stationärer Stereo-SVF-Abschnitte (2×/4× ILP über serielle Stufen,
    /// bitgleich zu sequentiellem `schritt`, ohne Zwischen-Speicherzugriffe auf `buf`).
    #[inline]
    pub fn prozess_kette(stufen: &mut [SvfStereo], buf: &mut [[f64; 2]]) {
        let mut idx = 0;
        let n = stufen.len();
        while idx + 4 <= n {
            let [f0, f1, f2, f3] = &mut stufen[idx..idx + 4] else { unreachable!() };
            if f0.rest == 0 && f1.rest == 0 && f2.rest == 0 && f3.rest == 0 {
                let (mut s10_0, mut s11_0, mut s20_0, mut s21_0) = (f0.s1[0], f0.s1[1], f0.s2[0], f0.s2[1]);
                let (mut s10_1, mut s11_1, mut s20_1, mut s21_1) = (f1.s1[0], f1.s1[1], f1.s2[0], f1.s2[1]);
                let (mut s10_2, mut s11_2, mut s20_2, mut s21_2) = (f2.s1[0], f2.s1[1], f2.s2[0], f2.s2[1]);
                let (mut s10_3, mut s11_3, mut s20_3, mut s21_3) = (f3.s1[0], f3.s1[1], f3.s2[0], f3.s2[1]);
                let (a1_0, a2_0, a3_0, m1_0, m2_0, ch_0) = (f0.a1, f0.a2, f0.a3, f0.m1, f0.m2, f0.c.ch);
                let (a1_1, a2_1, a3_1, m1_1, m2_1, ch_1) = (f1.a1, f1.a2, f1.a3, f1.m1, f1.m2, f1.c.ch);
                let (a1_2, a2_2, a3_2, m1_2, m2_2, ch_2) = (f2.a1, f2.a2, f2.a3, f2.m1, f2.m2, f2.c.ch);
                let (a1_3, a2_3, a3_3, m1_3, m2_3, ch_3) = (f3.a1, f3.a2, f3.a3, f3.m1, f3.m2, f3.c.ch);
                for x in buf.iter_mut() {
                    let (mut x0, mut x1) = (x[0], x[1]);
                    // Stufe 0
                    let (v30, v31) = (x0 - s20_0, x1 - s21_0);
                    let (v10, v11) = (a1_0 * s10_0 + a2_0 * v30, a1_0 * s11_0 + a2_0 * v31);
                    let (v20, v21) = (s20_0 + a2_0 * s10_0 + a3_0 * v30, s21_0 + a2_0 * s11_0 + a3_0 * v31);
                    s10_0 = 2.0 * v10 - s10_0;
                    s11_0 = 2.0 * v11 - s11_0;
                    s20_0 = 2.0 * v20 - s20_0;
                    s21_0 = 2.0 * v21 - s21_0;
                    x0 = ch_0 * x0 + m1_0 * v10 + m2_0 * v20;
                    x1 = ch_0 * x1 + m1_0 * v11 + m2_0 * v21;
                    // Stufe 1
                    let (v30, v31) = (x0 - s20_1, x1 - s21_1);
                    let (v10, v11) = (a1_1 * s10_1 + a2_1 * v30, a1_1 * s11_1 + a2_1 * v31);
                    let (v20, v21) = (s20_1 + a2_1 * s10_1 + a3_1 * v30, s21_1 + a2_1 * s11_1 + a3_1 * v31);
                    s10_1 = 2.0 * v10 - s10_1;
                    s11_1 = 2.0 * v11 - s11_1;
                    s20_1 = 2.0 * v20 - s20_1;
                    s21_1 = 2.0 * v21 - s21_1;
                    x0 = ch_1 * x0 + m1_1 * v10 + m2_1 * v20;
                    x1 = ch_1 * x1 + m1_1 * v11 + m2_1 * v21;
                    // Stufe 2
                    let (v30, v31) = (x0 - s20_2, x1 - s21_2);
                    let (v10, v11) = (a1_2 * s10_2 + a2_2 * v30, a1_2 * s11_2 + a2_2 * v31);
                    let (v20, v21) = (s20_2 + a2_2 * s10_2 + a3_2 * v30, s21_2 + a2_2 * s11_2 + a3_2 * v31);
                    s10_2 = 2.0 * v10 - s10_2;
                    s11_2 = 2.0 * v11 - s11_2;
                    s20_2 = 2.0 * v20 - s20_2;
                    s21_2 = 2.0 * v21 - s21_2;
                    x0 = ch_2 * x0 + m1_2 * v10 + m2_2 * v20;
                    x1 = ch_2 * x1 + m1_2 * v11 + m2_2 * v21;
                    // Stufe 3
                    let (v30, v31) = (x0 - s20_3, x1 - s21_3);
                    let (v10, v11) = (a1_3 * s10_3 + a2_3 * v30, a1_3 * s11_3 + a2_3 * v31);
                    let (v20, v21) = (s20_3 + a2_3 * s10_3 + a3_3 * v30, s21_3 + a2_3 * s11_3 + a3_3 * v31);
                    s10_3 = 2.0 * v10 - s10_3;
                    s11_3 = 2.0 * v11 - s11_3;
                    s20_3 = 2.0 * v20 - s20_3;
                    s21_3 = 2.0 * v21 - s21_3;
                    x[0] = ch_3 * x0 + m1_3 * v10 + m2_3 * v20;
                    x[1] = ch_3 * x1 + m1_3 * v11 + m2_3 * v21;
                }
                f0.s1 = [s10_0, s11_0];
                f0.s2 = [s20_0, s21_0];
                f1.s1 = [s10_1, s11_1];
                f1.s2 = [s20_1, s21_1];
                f2.s1 = [s10_2, s11_2];
                f2.s2 = [s20_2, s21_2];
                f3.s1 = [s10_3, s11_3];
                f3.s2 = [s20_3, s21_3];
            } else {
                f0.prozess_stueck(buf);
                f1.prozess_stueck(buf);
                f2.prozess_stueck(buf);
                f3.prozess_stueck(buf);
            }
            idx += 4;
        }
        while idx + 2 <= n {
            let [f0, f1] = &mut stufen[idx..idx + 2] else { unreachable!() };
            if f0.rest == 0 && f1.rest == 0 {
                let (mut s10_0, mut s11_0, mut s20_0, mut s21_0) = (f0.s1[0], f0.s1[1], f0.s2[0], f0.s2[1]);
                let (mut s10_1, mut s11_1, mut s20_1, mut s21_1) = (f1.s1[0], f1.s1[1], f1.s2[0], f1.s2[1]);
                let (a1_0, a2_0, a3_0, m1_0, m2_0, ch_0) = (f0.a1, f0.a2, f0.a3, f0.m1, f0.m2, f0.c.ch);
                let (a1_1, a2_1, a3_1, m1_1, m2_1, ch_1) = (f1.a1, f1.a2, f1.a3, f1.m1, f1.m2, f1.c.ch);
                for x in buf.iter_mut() {
                    let (mut x0, mut x1) = (x[0], x[1]);
                    let (v30, v31) = (x0 - s20_0, x1 - s21_0);
                    let (v10, v11) = (a1_0 * s10_0 + a2_0 * v30, a1_0 * s11_0 + a2_0 * v31);
                    let (v20, v21) = (s20_0 + a2_0 * s10_0 + a3_0 * v30, s21_0 + a2_0 * s11_0 + a3_0 * v31);
                    s10_0 = 2.0 * v10 - s10_0;
                    s11_0 = 2.0 * v11 - s11_0;
                    s20_0 = 2.0 * v20 - s20_0;
                    s21_0 = 2.0 * v21 - s21_0;
                    x0 = ch_0 * x0 + m1_0 * v10 + m2_0 * v20;
                    x1 = ch_0 * x1 + m1_0 * v11 + m2_0 * v21;

                    let (v30, v31) = (x0 - s20_1, x1 - s21_1);
                    let (v10, v11) = (a1_1 * s10_1 + a2_1 * v30, a1_1 * s11_1 + a2_1 * v31);
                    let (v20, v21) = (s20_1 + a2_1 * s10_1 + a3_1 * v30, s21_1 + a2_1 * s11_1 + a3_1 * v31);
                    s10_1 = 2.0 * v10 - s10_1;
                    s11_1 = 2.0 * v11 - s11_1;
                    s20_1 = 2.0 * v20 - s20_1;
                    s21_1 = 2.0 * v21 - s21_1;
                    x[0] = ch_1 * x0 + m1_1 * v10 + m2_1 * v20;
                    x[1] = ch_1 * x1 + m1_1 * v11 + m2_1 * v21;
                }
                f0.s1 = [s10_0, s11_0];
                f0.s2 = [s20_0, s21_0];
                f1.s1 = [s10_1, s11_1];
                f1.s2 = [s20_1, s21_1];
            } else {
                f0.prozess_stueck(buf);
                f1.prozess_stueck(buf);
            }
            idx += 2;
        }
        if idx < n {
            stufen[idx].prozess_stueck(buf);
        }
    }
}

/// Koeffizienten-Zustand eines Kanals für [`SvfPaar`].
#[derive(Clone, Copy, Debug)]
struct SvfKoeffZustand {
    c: Koeff,
    ziel_c: Koeff,
    d: Koeff,
    rest: u32,
    a1: f64,
    a2: f64,
    a3: f64,
    m1: f64,
    m2: f64,
    nr_ok: bool,
}

impl SvfKoeffZustand {
    fn neu() -> Self {
        let mut s = SvfKoeffZustand {
            c: Koeff::DURCHLASS,
            ziel_c: Koeff::DURCHLASS,
            d: Koeff::DURCHLASS,
            rest: 0,
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            m1: 0.0,
            m2: 0.0,
            nr_ok: true,
        };
        s.pole();
        s
    }

    #[inline(always)]
    fn pole(&mut self) {
        self.a1 = 1.0 / (1.0 + self.c.g * (self.c.g + self.c.k));
        self.a2 = self.c.g * self.a1;
        self.a3 = self.c.g * self.a2;
        self.m1 = self.c.cb - self.c.ch * self.c.k;
        self.m2 = self.c.cl - self.c.ch;
    }

    #[inline(always)]
    fn pole_nr(&mut self) {
        let nenner = 1.0 + self.c.g * (self.c.g + self.c.k);
        self.a1 *= 2.0 - nenner * self.a1;
        self.a2 = self.c.g * self.a1;
        self.a3 = self.c.g * self.a2;
        self.m1 = self.c.cb - self.c.ch * self.c.k;
        self.m2 = self.c.cl - self.c.ch;
    }

    #[inline]
    fn setzen(&mut self, c: &Koeff) {
        self.c = *c;
        self.ziel_c = *c;
        self.rest = 0;
        self.pole();
    }

    #[inline]
    fn ziel(&mut self, c: &Koeff, schritte: u32) {
        if schritte == 0 || *c == self.c {
            self.setzen(c);
            return;
        }
        let n = schritte as f64;
        self.ziel_c = *c;
        self.d = Koeff { g: (c.g - self.c.g) / n, k: (c.k - self.c.k) / n, ch: (c.ch - self.c.ch) / n, cb: (c.cb - self.c.cb) / n, cl: (c.cl - self.c.cl) / n };
        let d0 = 1.0 + self.c.g * (self.c.g + self.c.k);
        let d1 = 1.0 + c.g * (c.g + c.k);
        self.nr_ok = (d1 - d0).abs() < 1.0e-2 * n * d0.min(d1);
        self.rest = schritte;
    }

    #[inline(always)]
    fn weiter(&mut self) {
        if self.rest > 0 {
            self.rest -= 1;
            if self.rest == 0 {
                self.c = self.ziel_c;
                self.pole();
            } else {
                let d = self.d;
                self.c.ch += d.ch;
                self.c.cb += d.cb;
                self.c.cl += d.cl;
                if d.g != 0.0 || d.k != 0.0 {
                    self.c.g += d.g;
                    self.c.k += d.k;
                    if self.nr_ok {
                        self.pole_nr();
                    } else {
                        self.pole();
                    }
                } else {
                    self.m1 = self.c.cb - self.c.ch * self.c.k;
                    self.m2 = self.c.cl - self.c.ch;
                }
            }
        }
    }
}

/// Stereo-SVF für das dynamische Bandfilter: bei gekoppeltem Stereo (`k0 == k1`, Standardfall)
/// rechnet nur ein Koeffizientensatz für beide Kanäle (1× `pole` + SSE2-vektorisierte Zustände);
/// bei entkoppeltem Stereo oder Mitte/Seite schaltet es nahtlos auf zwei getrennte Sätze um.
#[derive(Clone, Copy, Debug)]
pub struct SvfPaar {
    k0: SvfKoeffZustand,
    k1: SvfKoeffZustand,
    gekoppelt: bool,
    s1: [f64; 2],
    s2: [f64; 2],
}

impl Default for SvfPaar {
    fn default() -> Self {
        SvfPaar::neu()
    }
}

impl SvfPaar {
    pub fn neu() -> SvfPaar {
        let k = SvfKoeffZustand::neu();
        SvfPaar { k0: k, k1: k, gekoppelt: true, s1: [0.0; 2], s2: [0.0; 2] }
    }

    /// Gemeinsames Ziel für beide Kanäle (gekoppeltes Stereo).
    #[inline]
    pub fn ziel_beide(&mut self, c: &Koeff, schritte: u32) {
        if self.gekoppelt {
            self.k0.ziel(c, schritte);
        } else if schritte == 0 || (self.k0.c == self.k1.c && self.k0.rest == 0 && self.k1.rest == 0) {
            self.gekoppelt = true;
            self.k0.ziel(c, schritte);
            self.k1 = self.k0;
        } else {
            self.k0.ziel(c, schritte);
            self.k1.ziel(c, schritte);
        }
    }

    /// Ziel für einen einzelnen Kanal `kanal` (0 oder 1); entkoppelt bei Bedarf nahtlos.
    #[inline]
    pub fn ziel_kanal(&mut self, kanal: usize, c: &Koeff, schritte: u32) {
        if self.gekoppelt {
            self.k1 = self.k0;
            self.gekoppelt = false;
        }
        if kanal == 0 {
            self.k0.ziel(c, schritte);
        } else {
            self.k1.ziel(c, schritte);
        }
    }

    pub fn zuruecksetzen(&mut self) {
        self.s1 = [0.0; 2];
        self.s2 = [0.0; 2];
    }

    #[inline]
    pub fn gleitet(&self) -> bool {
        if self.gekoppelt { self.k0.rest > 0 } else { self.k0.rest > 0 || self.k1.rest > 0 }
    }

    #[inline]
    pub fn still(&self) -> bool {
        self.s1[0].abs() < 1.0e-18 && self.s1[1].abs() < 1.0e-18 && self.s2[0].abs() < 1.0e-18 && self.s2[1].abs() < 1.0e-18
    }

    #[inline(always)]
    pub fn schritt(&mut self, x: [f64; 2]) -> [f64; 2] {
        if self.gekoppelt {
            self.k0.weiter();
            let k = &self.k0;
            let v3_0 = x[0] - self.s2[0];
            let v3_1 = x[1] - self.s2[1];
            let v1_0 = k.a1 * self.s1[0] + k.a2 * v3_0;
            let v1_1 = k.a1 * self.s1[1] + k.a2 * v3_1;
            let v2_0 = self.s2[0] + k.a2 * self.s1[0] + k.a3 * v3_0;
            let v2_1 = self.s2[1] + k.a2 * self.s1[1] + k.a3 * v3_1;
            self.s1 = [2.0 * v1_0 - self.s1[0], 2.0 * v1_1 - self.s1[1]];
            self.s2 = [2.0 * v2_0 - self.s2[0], 2.0 * v2_1 - self.s2[1]];
            [
                k.c.ch * x[0] + k.m1 * v1_0 + k.m2 * v2_0,
                k.c.ch * x[1] + k.m1 * v1_1 + k.m2 * v2_1,
            ]
        } else {
            self.k0.weiter();
            self.k1.weiter();
            let k0 = &self.k0;
            let k1 = &self.k1;
            let v3_0 = x[0] - self.s2[0];
            let v1_0 = k0.a1 * self.s1[0] + k0.a2 * v3_0;
            let v2_0 = self.s2[0] + k0.a2 * self.s1[0] + k0.a3 * v3_0;
            self.s1[0] = 2.0 * v1_0 - self.s1[0];
            self.s2[0] = 2.0 * v2_0 - self.s2[0];
            let v3_1 = x[1] - self.s2[1];
            let v1_1 = k1.a1 * self.s1[1] + k1.a2 * v3_1;
            let v2_1 = self.s2[1] + k1.a2 * self.s1[1] + k1.a3 * v3_1;
            self.s1[1] = 2.0 * v1_1 - self.s1[1];
            self.s2[1] = 2.0 * v2_1 - self.s2[1];
            [
                k0.c.ch * x[0] + k0.m1 * v1_0 + k0.m2 * v2_0,
                k1.c.ch * x[1] + k1.m1 * v1_1 + k1.m2 * v2_1,
            ]
        }
    }

    /// Blockweise Stereo-Verarbeitung im Register (stationär & gleitend, bitgleich zu `schritt`).
    #[inline]
    pub fn prozess_stueck(&mut self, buf: &mut [[f64; 2]]) {
        if self.gekoppelt {
            let (mut s10, mut s11) = (self.s1[0], self.s1[1]);
            let (mut s20, mut s21) = (self.s2[0], self.s2[1]);
            if self.k0.rest == 0 {
                let k = &self.k0;
                let (a1, a2, a3, m1, m2, ch) = (k.a1, k.a2, k.a3, k.m1, k.m2, k.c.ch);
                for x in buf.iter_mut() {
                    let (x0, x1) = (x[0], x[1]);
                    let (v30, v31) = (x0 - s20, x1 - s21);
                    let (v10, v11) = (a1 * s10 + a2 * v30, a1 * s11 + a2 * v31);
                    let (v20, v21) = (s20 + a2 * s10 + a3 * v30, s21 + a2 * s11 + a3 * v31);
                    s10 = 2.0 * v10 - s10;
                    s11 = 2.0 * v11 - s11;
                    s20 = 2.0 * v20 - s20;
                    s21 = 2.0 * v21 - s21;
                    x[0] = ch * x0 + m1 * v10 + m2 * v20;
                    x[1] = ch * x1 + m1 * v11 + m2 * v21;
                }
            } else {
                let mut k = self.k0;
                for x in buf.iter_mut() {
                    k.weiter();
                    let (x0, x1) = (x[0], x[1]);
                    let (v30, v31) = (x0 - s20, x1 - s21);
                    let (v10, v11) = (k.a1 * s10 + k.a2 * v30, k.a1 * s11 + k.a2 * v31);
                    let (v20, v21) = (s20 + k.a2 * s10 + k.a3 * v30, s21 + k.a2 * s11 + k.a3 * v31);
                    s10 = 2.0 * v10 - s10;
                    s11 = 2.0 * v11 - s11;
                    s20 = 2.0 * v20 - s20;
                    s21 = 2.0 * v21 - s21;
                    x[0] = k.c.ch * x0 + k.m1 * v10 + k.m2 * v20;
                    x[1] = k.c.ch * x1 + k.m1 * v11 + k.m2 * v21;
                }
                self.k0 = k;
            }
            self.s1 = [s10, s11];
            self.s2 = [s20, s21];
            return;
        }
        for x in buf.iter_mut() {
            *x = self.schritt(*x);
        }
    }

    /// Verschmolzene Kette dynamischer Stereo-SVF-Abschnitte (2× ILP für stationäre wie gleitende
    /// Abschnitte, bitgleich zu `schritt`, keine Zwischen-Stores in `buf`).
    #[inline]
    pub fn prozess_kette(stufen: &mut [SvfPaar], buf: &mut [[f64; 2]]) {
        let mut idx = 0;
        let n = stufen.len();
        while idx + 2 <= n {
            let [f0, f1] = &mut stufen[idx..idx + 2] else { unreachable!() };
            if f0.gekoppelt && f1.gekoppelt {
                let (mut s10_0, mut s11_0, mut s20_0, mut s21_0) = (f0.s1[0], f0.s1[1], f0.s2[0], f0.s2[1]);
                let (mut s10_1, mut s11_1, mut s20_1, mut s21_1) = (f1.s1[0], f1.s1[1], f1.s2[0], f1.s2[1]);
                if f0.k0.rest == 0 && f1.k0.rest == 0 {
                    let (a1_0, a2_0, a3_0, m1_0, m2_0, ch_0) = (f0.k0.a1, f0.k0.a2, f0.k0.a3, f0.k0.m1, f0.k0.m2, f0.k0.c.ch);
                    let (a1_1, a2_1, a3_1, m1_1, m2_1, ch_1) = (f1.k0.a1, f1.k0.a2, f1.k0.a3, f1.k0.m1, f1.k0.m2, f1.k0.c.ch);
                    for x in buf.iter_mut() {
                        let (mut x0, mut x1) = (x[0], x[1]);
                        let (v30, v31) = (x0 - s20_0, x1 - s21_0);
                        let (v10, v11) = (a1_0 * s10_0 + a2_0 * v30, a1_0 * s11_0 + a2_0 * v31);
                        let (v20, v21) = (s20_0 + a2_0 * s10_0 + a3_0 * v30, s21_0 + a2_0 * s11_0 + a3_0 * v31);
                        s10_0 = 2.0 * v10 - s10_0;
                        s11_0 = 2.0 * v11 - s11_0;
                        s20_0 = 2.0 * v20 - s20_0;
                        s21_0 = 2.0 * v21 - s21_0;
                        x0 = ch_0 * x0 + m1_0 * v10 + m2_0 * v20;
                        x1 = ch_0 * x1 + m1_0 * v11 + m2_0 * v21;

                        let (v30, v31) = (x0 - s20_1, x1 - s21_1);
                        let (v10, v11) = (a1_1 * s10_1 + a2_1 * v30, a1_1 * s11_1 + a2_1 * v31);
                        let (v20, v21) = (s20_1 + a2_1 * s10_1 + a3_1 * v30, s21_1 + a2_1 * s11_1 + a3_1 * v31);
                        s10_1 = 2.0 * v10 - s10_1;
                        s11_1 = 2.0 * v11 - s11_1;
                        s20_1 = 2.0 * v20 - s20_1;
                        s21_1 = 2.0 * v21 - s21_1;
                        x[0] = ch_1 * x0 + m1_1 * v10 + m2_1 * v20;
                        x[1] = ch_1 * x1 + m1_1 * v11 + m2_1 * v21;
                    }
                } else {
                    let mut k0 = f0.k0;
                    let mut k1 = f1.k0;
                    for x in buf.iter_mut() {
                        k0.weiter();
                        k1.weiter();
                        let (mut x0, mut x1) = (x[0], x[1]);
                        let (v30, v31) = (x0 - s20_0, x1 - s21_0);
                        let (v10, v11) = (k0.a1 * s10_0 + k0.a2 * v30, k0.a1 * s11_0 + k0.a2 * v31);
                        let (v20, v21) = (s20_0 + k0.a2 * s10_0 + k0.a3 * v30, s21_0 + k0.a2 * s11_0 + k0.a3 * v31);
                        s10_0 = 2.0 * v10 - s10_0;
                        s11_0 = 2.0 * v11 - s11_0;
                        s20_0 = 2.0 * v20 - s20_0;
                        s21_0 = 2.0 * v21 - s21_0;
                        x0 = k0.c.ch * x0 + k0.m1 * v10 + k0.m2 * v20;
                        x1 = k0.c.ch * x1 + k0.m1 * v11 + k0.m2 * v21;

                        let (v30, v31) = (x0 - s20_1, x1 - s21_1);
                        let (v10, v11) = (k1.a1 * s10_1 + k1.a2 * v30, k1.a1 * s11_1 + k1.a2 * v31);
                        let (v20, v21) = (s20_1 + k1.a2 * s10_1 + k1.a3 * v30, s21_1 + k1.a2 * s11_1 + k1.a3 * v31);
                        s10_1 = 2.0 * v10 - s10_1;
                        s11_1 = 2.0 * v11 - s11_1;
                        s20_1 = 2.0 * v20 - s20_1;
                        s21_1 = 2.0 * v21 - s21_1;
                        x[0] = k1.c.ch * x0 + k1.m1 * v10 + k1.m2 * v20;
                        x[1] = k1.c.ch * x1 + k1.m1 * v11 + k1.m2 * v21;
                    }
                    f0.k0 = k0;
                    f1.k0 = k1;
                }
                f0.s1 = [s10_0, s11_0];
                f0.s2 = [s20_0, s21_0];
                f1.s1 = [s10_1, s11_1];
                f1.s2 = [s20_1, s21_1];
            } else {
                f0.prozess_stueck(buf);
                f1.prozess_stueck(buf);
            }
            idx += 2;
        }
        if idx < n {
            stufen[idx].prozess_stueck(buf);
        }
    }
}

/// Eine Bandgrenze mit ihrer Flanke.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kante {
    /// Flanke / 6 dB je Oktave, 1 … 8, stufenlos
    pub m: f64,
}

impl Kante {
    /// Aus der Flanke in dB je Oktave (6 … 48, stufenlos).
    pub fn aus_flanke(db_okt: f64) -> Kante {
        let m = db_okt / 6.0;
        Kante { m: if m.is_finite() { m.clamp(1.0, 8.0) } else { 4.0 } }
    }

    /// `m` der Weiche (Modus „Minimal“, Detektor): Das Vorbild rechnet dort in Stufen von
    /// 12 dB/Okt (M: 9, 10,5 und 15 dB/Okt wie 12; 18 und 21 wie 24; 27 wie 24; 30 und 33 wie
    /// 36; 39 wie 36; 42 und 45 wie 48). Unter 9 dB/Okt die Weiche erster Ordnung (M bei 6 und
    /// 7,5 dB/Okt: keine Phasendrehung).
    #[inline]
    pub fn weichen_m(self) -> usize {
        if self.m < 1.5 { 1 } else { (2 * ((self.m + 1.0) / 2.0).floor() as usize).clamp(2, 8) }
    }

    /// Rechnet die Weiche diese Kante gleich wie `o`?
    #[inline]
    pub fn gleiche_weiche(self, o: Kante) -> bool {
        self.weichen_m() == o.weichen_m()
    }

    /// Butterworth-Ordnung der Weiche je Durchgang
    #[inline]
    pub fn n(self) -> usize {
        let m = self.weichen_m();
        if m % 2 == 0 { m / 2 } else { m }
    }

    /// Vielfachheit der Weiche: 2 (Linkwitz-Riley), bei 6 dB/Okt 1
    #[inline]
    pub fn q(self) -> usize {
        if self.weichen_m() % 2 == 0 { 2 } else { 1 }
    }

    /// Zahl der konjugierten Polpaare je Durchgang
    #[inline]
    pub fn paare(self) -> usize {
        self.n() / 2
    }

    /// Hat der Durchgang einen reellen Pol?
    #[inline]
    pub fn reell(self) -> bool {
        self.n() % 2 == 1
    }

    /// Winkel des Polpaars `j` (0 …) von der negativen reellen Achse; die Dämpfung des Paars
    /// ist `k = 2·cos(Winkel)`.
    #[inline]
    pub fn winkel(self, j: usize) -> f64 {
        0.5 * PI - PI * (2 * j + 1) as f64 / (2.0 * self.n() as f64)
    }

    /// Zahl der Abschnitte zweiter Ordnung für Tief- oder Hochpass dieser Kante
    #[inline]
    pub fn abschnitte(self) -> usize {
        self.q() * (self.paare() + self.reell() as usize)
    }

    /// Betrags-Gewicht des Tiefpasses dieser Kante bei `f` (Eckfrequenz `fc`), wie es im
    /// linearphasigen Modus gilt (M, auch für gebrochene Flanken auf 0,02 dB):
    /// `1 / (1 + (f/fc)^m)`.
    #[inline]
    pub fn gewicht_tief(self, f: f64, fc: f64) -> f64 {
        1.0 / (1.0 + (f / fc).powf(self.m))
    }

    /// Vorzeichen des Hochpass-Zweigs, damit Tief- und Hochpass sich zum Allpass ergänzen:
    /// Linkwitz-Riley der Ordnung `2n` braucht `(−1)^n`.
    #[inline]
    pub fn hochpass_vorzeichen(self) -> f64 {
        if self.q() == 2 && self.n() % 2 == 1 { -1.0 } else { 1.0 }
    }

    /// Tiefpass (`hoch = false`) oder Hochpass der Kante bei `fc` als Abschnitte.
    pub fn pass(self, hoch: bool, fc: f64, abtastrate: f64, aus: &mut [Koeff; MAX_JE_KANTE]) -> usize {
        let g = g_von(fc, abtastrate);
        let (ch, cl) = if hoch { (1.0, 0.0) } else { (0.0, 1.0) };
        let mut i = 0;
        for _ in 0..self.q() {
            for j in 0..self.paare() {
                aus[i] = Koeff { g, k: 2.0 * self.winkel(j).cos(), ch, cb: 0.0, cl };
                i += 1;
            }
            if self.reell() {
                // erster Ordnung, mit (s + 1) erweitert: s(s+1)/(s+1)² bzw. (s+1)/(s+1)²
                aus[i] = Koeff { g, k: 2.0, ch, cb: 1.0, cl };
                i += 1;
            }
        }
        i
    }

    /// Butterworth-Tiefpass oder -Hochpass derselben Steilheit wie die Weiche (Ordnung
    /// [`Kante::weichen_m`]): an der Ecke −3 dB statt −6 dB, im Durchlass flacher.
    pub fn butterworth(self, hoch: bool, fc: f64, abtastrate: f64, aus: &mut [Koeff; MAX_JE_KANTE]) -> usize {
        let g = g_von(fc, abtastrate);
        let (ch, cl) = if hoch { (1.0, 0.0) } else { (0.0, 1.0) };
        let m = self.weichen_m();
        let mut i = 0;
        for j in 0..m / 2 {
            let winkel = 0.5 * PI - PI * (2 * j + 1) as f64 / (2.0 * m as f64);
            aus[i] = Koeff { g, k: 2.0 * winkel.cos(), ch, cb: 0.0, cl };
            i += 1;
        }
        if m % 2 == 1 {
            aus[i] = Koeff { g, k: 2.0, ch, cb: 1.0, cl };
            i += 1;
        }
        i
    }

    /// Der Allpass, zu dem sich Tief- und Hochpass der Kante ergänzen (mit
    /// [`Kante::hochpass_vorzeichen`]). (B) Linkwitz-Riley `2n`: `B_n(−s) / B_n(s)`.
    /// Butterworth ungerader Ordnung `m`: die Paare mit den Winkeln `π(2j+1)/m < π/2`
    /// (eigene Herleitung aus den Nullstellen von `1 + s^m`; Test `kanten_ergaenzen_sich`).
    pub fn allpass(self, fc: f64, abtastrate: f64, aus: &mut [Koeff; MAX_JE_KANTE]) -> usize {
        let g = g_von(fc, abtastrate);
        let mut i = 0;
        if self.q() == 2 {
            for j in 0..self.paare() {
                let k = 2.0 * self.winkel(j).cos();
                aus[i] = Koeff { g, k, ch: 1.0, cb: -k, cl: 1.0 };
                i += 1;
            }
            if self.reell() {
                // (1 − s)/(1 + s), erweitert mit (1 + s)
                aus[i] = Koeff { g, k: 2.0, ch: -1.0, cb: 0.0, cl: 1.0 };
                i += 1;
            }
        } else {
            let m = self.weichen_m();
            let mut j = 0;
            while 2 * (2 * j + 1) < m {
                let k = 2.0 * (PI * (2 * j + 1) as f64 / m as f64).cos();
                aus[i] = Koeff { g, k, ch: 1.0, cb: -k, cl: 1.0 };
                i += 1;
                j += 1;
            }
        }
        i
    }
}

/// Bauart eines Bands: welche Kanten es hat und mit welcher Flanke.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bauart {
    /// untere Kante (`None`: das Band reicht bis 0 Hz)
    pub unten: Option<Kante>,
    /// obere Kante (`None`: das Band reicht bis ganz oben)
    pub oben: Option<Kante>,
}

impl Bauart {
    /// Dieselben Kanten vorhanden? Dann braucht das dynamische Filter keinen Umbau: Die
    /// Flanken gleiten.
    pub fn gleich_gebaut(&self, o: &Bauart) -> bool {
        self.unten.is_some() == o.unten.is_some() && self.oben.is_some() == o.oben.is_some()
    }

    /// Dieselben Kanten, und die Weiche rechnet sie gleich (Detektor, Modus „Minimal“)?
    pub fn gleiche_weiche(&self, o: &Bauart) -> bool {
        let gleich = |a: Option<Kante>, b: Option<Kante>| match (a, b) {
            (Some(a), Some(b)) => a.gleiche_weiche(b),
            (None, None) => true,
            _ => false,
        };
        gleich(self.unten, o.unten) && gleich(self.oben, o.oben)
    }

    /// Zahl der Abschnitte des dynamischen Filters je Kanal: untere Kante, obere Kante. Die
    /// der oberen liegen ab dem Platz [`MAX_JE_KANTE`].
    pub fn abschnitte(&self) -> (usize, usize) {
        (self.unten.map_or(0, |k| abschnitte_dynamisch(k.m)), self.oben.map_or(0, |k| abschnitte_dynamisch(k.m)))
    }
}

// ---------------------------------------------------------------------------
// Das dynamische Bandfilter
// ---------------------------------------------------------------------------

/// Stumm im Modus „Dynamisch“: Das Vorbild senkt das Band um 60 dB (M: Plateau eines breiten
/// stummen Bands −60,00 dB).
pub const STUMM_GAIN: f64 = 0.001;

/// Zahl der Abschnitte einer Kante des dynamischen Filters.
#[inline]
fn abschnitte_dynamisch(m: f64) -> usize {
    if m <= 2.0 {
        1
    } else if m <= 4.0 {
        2
    } else if m <= 7.0 {
        3
    } else {
        4
    }
}

/// Aufbau einer Kante des dynamischen Filters ab 12 dB/Okt, je Stützstelle `m` bis zu vier
/// Abschnitte `(a, b, ea, eb)`: Pol-Polynom `a·s² + b·s + 1` (auf die Polfrequenz der Kante
/// normiert, `a = 0`: erster Ordnung, `a = b = 0`: kein Abschnitt), Nullstellen-Polynom
/// `a·ρ^(−ea)·s² + b·ρ^(−eb)·s + 1` mit `ρ = γ^(−1/m)` und dem Plateau `γ`.
///
/// (B) Bei 12, 24, 36 und 48 dB/Okt sind es zwei gleiche Butterworth-Filter hintereinander
/// (Linkwitz-Riley): Die Nullstellen sind die um `ρ` geschobenen Pole. (M) Alle anderen Zeilen
/// sind am Vorbild gemessen: Pole und Nullstellen aus der Anpassung einer rationalen Funktion
/// an Betrag und Phase eines Bands 200 Hz – 2 kHz mit −12 dB (30 dB/Okt: +12 dB), Fehler der
/// Anpassung unter 0,001 dB (Abschnitt „Dynamisch“ im Bericht). Zwischen den Stützstellen
/// mischt `Kantenbau::koeff` die Abschnitte.
const W2: f64 = std::f64::consts::SQRT_2;
#[rustfmt::skip]
const STUETZEN: [(f64, [[f64; 4]; MAX_JE_KANTE]); 17] = [
    (2.00, [[1.000000, 2.000000, 2.000000, 1.000000], [0.0; 4], [0.0; 4], [0.0; 4]]),
    (2.25, [[0.823712, 1.678209, 1.026708, 0.526594], [0.000000, 0.994182, 0.000000, 1.238418], [0.0; 4], [0.0; 4]]),
    (2.50, [[0.911791, 1.642107, 1.674357, 0.837179], [0.000000, 0.954877, 0.000000, 0.824671], [0.0; 4], [0.0; 4]]),
    (2.75, [[0.943957, 1.516493, 1.842898, 0.921449], [0.000000, 0.971575, 0.000000, 0.907626], [0.0; 4], [0.0; 4]]),
    (3.00, [[0.967911, 1.417792, 2.008664, 1.004332], [0.000000, 0.983825, 0.000000, 0.989876], [0.0; 4], [0.0; 4]]),
    (3.25, [[1.053124, 1.420580, 2.283868, 1.035520], [0.403258, 1.230701, 0.687889, 0.675830], [0.0; 4], [0.0; 4]]),
    (3.50, [[1.056334, 1.401890, 1.907680, 0.997194], [0.588372, 1.217090, 1.474271, 0.890882], [0.0; 4], [0.0; 4]]),
    (3.75, [[1.064645, 1.415277, 1.856732, 1.021769], [0.749686, 1.288915, 1.839095, 0.949670], [0.0; 4], [0.0; 4]]),
    (4.00, [[1.000000, W2, 2.000000, 1.000000], [1.000000, W2, 2.000000, 1.000000], [0.0; 4], [0.0; 4]]),
    (4.50, [[1.038240, 1.282480, 1.983778, 1.137455], [0.839859, 1.257020, 2.014691, 1.081279], [0.000000, 0.588174, 0.000000, 0.651443], [0.0; 4]]),
    (5.00, [[1.031994, 1.127301, 2.176741, 1.135283], [0.970104, 1.378251, 2.175029, 1.106764], [0.000000, 0.916294, 0.000000, 0.660495], [0.0; 4]]),
    (5.50, [[0.988805, 1.091882, 1.935130, 0.967565], [0.985860, 1.093150, 1.932569, 0.966285], [0.987822, 1.888340, 1.633665, 0.816833], [0.0; 4]]),
    (6.00, [[1.000000, 1.000000, 2.000000, 1.000000], [1.000000, 1.000000, 2.000000, 1.000000], [1.000000, 2.000000, 2.000000, 1.000000], [0.0; 4]]),
    (6.50, [[1.005681, 0.941606, 2.033418, 1.016709], [0.998657, 0.941391, 2.038385, 1.019192], [1.046206, 2.006724, 2.426098, 1.214682], [0.0; 4]]),
    (7.00, [[1.010910, 0.862537, 1.995918, 1.016625], [0.993848, 0.861509, 1.997159, 0.998580], [1.084874, 2.002449, 3.009797, 1.515175], [0.0; 4]]),
    (7.50, [[1.006942, 0.822687, 2.017599, 1.008799], [0.997909, 0.818988, 2.027331, 0.992632], [1.102120, 1.970496, 3.200139, 1.650726], [0.000000, 0.681167, 0.000000, 0.256407]]),
    (8.00, [[1.000000, 0.765367, 2.000000, 1.000000], [1.000000, 0.765367, 2.000000, 1.000000], [1.000000, 1.847759, 2.000000, 1.000000], [1.000000, 1.847759, 2.000000, 1.000000]]),
];

/// Unter 12 dB/Okt hat eine Kante einen doppelten reellen Pol und zwei reelle Nullstellen bei
/// `Pol·ρ^w1` und `Pol·ρ^w2`: `(m, w1, w2)` (M bei 6, 7,5, 9 und 10,5 dB/Okt mit −12 dB; bei
/// 6 dB/Okt hebt die erste Nullstelle einen Pol auf, es bleibt ein Filter erster Ordnung).
const FLACH: [(f64, f64, f64); 5] = [(1.0, 0.0, 1.0), (1.25, 0.0, 1.098), (1.5, 0.0747, 1.425), (1.75, 0.35, 1.40), (2.0, 1.0, 1.0)];

/// Kleinste Koeffizienten, die noch als Abschnitt zählen
const EPS_ABSCHNITT: f64 = 1.0e-9;

/// Aufbau einer Kante für eine Flanke `m`: die beiden benachbarten Stützstellen und der Anteil
/// der oberen.
#[derive(Clone, Copy, Debug)]
struct Kantenbau {
    m: f64,
    n: usize,
    unten: [[f64; 4]; MAX_JE_KANTE],
    oben: [[f64; 4]; MAX_JE_KANTE],
    t: f64,
    /// `m < 2`: Gewichte der beiden reellen Nullstellen
    flach: Option<(f64, f64)>,
}

/// Wie eine Kante in das Filter eingeht.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seite {
    /// untere Kante: 1 unter ihr, das Plateau darüber
    Unten,
    /// obere Kante neben einer unteren: 1 unter ihr, der Kehrwert des Plateaus darüber
    Oben,
    /// obere Kante allein: das Plateau unter ihr, 1 darüber
    ObenAllein,
}

/// Pole und Nullstellen `(a, b, az, bz)` eines Abschnitts einer Stützstelle beim Schub
/// `ln ρ`, in der Form, in der er sich mit dem Abschnitt `partner` der Nachbarstelle mischen
/// lässt: Fehlt er, stehen seine Pole schon dort, wo die des Partners sind, und die Nullstellen
/// auf ihnen (neutral). Ist er erster Ordnung und der Partner zweiter, bekommt er einen
/// zweiten Pol am selben Ort, den seine Nullstelle aufhebt.
#[inline]
fn abschnitt_bei(zeile: &[f64; 4], partner: &[f64; 4], ln_rho: f64) -> [f64; 4] {
    let [a, b, ea, eb] = *zeile;
    if a > EPS_ABSCHNITT {
        let r = (-eb * ln_rho).exp();
        // verschobene Pole (Linkwitz-Riley): der Radius geht quadratisch ein
        let r2 = if ea == 2.0 * eb { r * r } else { (-ea * ln_rho).exp() };
        [a, b, a * r2, b * r]
    } else if b > EPS_ABSCHNITT {
        let r = (-eb * ln_rho).exp();
        if partner[0] > EPS_ABSCHNITT { [b * b, 2.0 * b, b * b * r, b * (1.0 + r)] } else { [0.0, b, 0.0, b * r] }
    } else {
        [partner[0], partner[1], partner[0], partner[1]]
    }
}

impl Kantenbau {
    fn neu(m: f64) -> Kantenbau {
        let m = m.clamp(1.0, 8.0);
        let n = abschnitte_dynamisch(m);
        let leer = [[0.0; 4]; MAX_JE_KANTE];
        if m < 2.0 {
            let mut gewichte = (1.0, 1.0);
            for p in FLACH.windows(2) {
                if m <= p[1].0 {
                    let t = (m - p[0].0) / (p[1].0 - p[0].0);
                    gewichte = (p[0].1 + t * (p[1].1 - p[0].1), p[0].2 + t * (p[1].2 - p[0].2));
                    break;
                }
            }
            return Kantenbau { m, n, unten: leer, oben: leer, t: 0.0, flach: Some(gewichte) };
        }
        let mut i = 0;
        while i + 2 < STUETZEN.len() && m > STUETZEN[i + 1].0 {
            i += 1;
        }
        let (m0, unten) = STUETZEN[i];
        let (m1, oben) = STUETZEN[i + 1];
        Kantenbau { m, n, unten, oben, t: ((m - m0) / (m1 - m0)).clamp(0.0, 1.0), flach: None }
    }

    /// Abschnitte der Kante mit den Polen bei `p` Hz für `ln ρ = −ln γ / m`. Zwischen zwei
    /// Stützstellen werden die Koeffizienten der Abschnitte linear gemischt ((A)); so ist das
    /// Filter an jeder Stützstelle das gemessene, dazwischen stetig, bei `ρ = 1` neutral und
    /// immer minimalphasig (alle Koeffizienten positiv).
    fn koeff(&self, p: f64, fs: f64, ln_rho: f64, seite: Seite, aus: &mut [Koeff]) {
        let om = g_von(p, fs);
        for (j, k) in aus[..self.n].iter_mut().enumerate() {
            let [a, b, az, bz] = match self.flach {
                Some((w1, w2)) => [1.0, 2.0, (-(w1 + w2) * ln_rho).exp(), (-w1 * ln_rho).exp() + (-w2 * ln_rho).exp()],
                None if self.t <= 0.0 => abschnitt_bei(&self.unten[j], &self.oben[j], ln_rho),
                None if self.t >= 1.0 => abschnitt_bei(&self.oben[j], &self.unten[j], ln_rho),
                None => {
                    let x = abschnitt_bei(&self.unten[j], &self.oben[j], ln_rho);
                    let y = abschnitt_bei(&self.oben[j], &self.unten[j], ln_rho);
                    let t = self.t;
                    [x[0] + t * (y[0] - x[0]), x[1] + t * (y[1] - x[1]), x[2] + t * (y[2] - x[2]), x[3] + t * (y[3] - x[3])]
                }
            };
            *k = if a > EPS_ABSCHNITT {
                let ra = a.sqrt();
                match seite {
                    Seite::Unten => Koeff { g: (om / ra).min(G_MAX), k: b / ra, ch: az / a, cb: bz / ra, cl: 1.0 },
                    Seite::Oben => Koeff { g: om * ra, k: b / ra, ch: a / az, cb: ra * bz / az, cl: 1.0 },
                    Seite::ObenAllein => Koeff { g: om * ra, k: b / ra, ch: 1.0, cb: bz / ra, cl: az / a },
                }
            } else if b > EPS_ABSCHNITT {
                // erster Ordnung, mit (s + 1) erweitert
                match seite {
                    Seite::Unten => {
                        let w = bz / b;
                        Koeff { g: (om / b).min(G_MAX), k: 2.0, ch: w, cb: 1.0 + w, cl: 1.0 }
                    }
                    Seite::Oben => {
                        let w = b / bz;
                        Koeff { g: om * b, k: 2.0, ch: w, cb: 1.0 + w, cl: 1.0 }
                    }
                    Seite::ObenAllein => {
                        let w = bz / b;
                        Koeff { g: om * b, k: 2.0, ch: 1.0, cb: 1.0 + w, cl: w }
                    }
                }
            } else {
                Koeff::DURCHLASS
            };
        }
    }
}

/// Größte vorverzerrte Eckfrequenz eines Abschnitts (Pole weit über der halben Abtastrate
/// liegen nach der bilinearen Abbildung ohnehin an ihr)
const G_MAX: f64 = 300.0;

/// Wie die Polspreizung eines Bands mit zwei Kanten berechnet wird.
#[derive(Clone, Copy, Debug)]
enum Regel {
    /// keine oder eine Kante: Pole an der Grenze, Plateau gleich dem Gain
    Einfach,
    /// beide Kanten gleich steil, ab 12 dB/Okt: `k = (f2/f1)^(m/2)`, `b0` das Gewicht der
    /// Bandmitte
    Gleich { m: f64, k: f64, b0: f64 },
    /// beide Kanten gleich steil, unter 12 dB/Okt
    Flach { m: f64, w1: f64, w2: f64, b0: f64 },
    /// verschieden steile Kanten: `u`, `v` und das Gewicht `bm` am Extremum des Gesetzes,
    /// `c` der Anteil des Zielwerts, unter den das Plateau nicht fällt
    Ungleich { m1: f64, m2: f64, u: f64, v: f64, bm: f64, c: f64 },
}

/// Entwurf des dynamischen Bandfilters. Ohne Zustand und ohne Speicherreservierung.
///
/// (M) So baut das Vorbild das Filter (aus den gemessenen Polen und Nullstellen, Nachrechnung
/// gegen die Messung im Bericht): zwei Stufen hintereinander, die untere von 1 auf das Plateau
/// `γ`, die obere von `γ` zurück auf 1. Die Nullstellen jeder Stufe sind die um `γ^(∓1/m)`
/// geschobenen Pole. Die Pole liegen nicht auf den Bandgrenzen, sondern um den Faktor `x`
/// nach außen gespreizt (`f1/x`, `f2·x`), und zwar so, dass die Bandmitte den Wert des Gesetzes
/// `T0 = 1 + (g − 1)·H(f1)·T(f2)` hat. Für zwei gleiche Kanten der Flanke `6·m` mit
/// `K = (f2/f1)^(m/2)`:
///
/// ```text
/// q = √(γ·T0),   K' = (1 − q) / (q − γ),   x = (K'/K)^(1/m)
/// ```
///
/// Das Plateau ist der Bandgain, aber bei Absenkungen nie tiefer als `T0/4` (M): Sonst liefen
/// die Nullstellen der beiden Stufen aneinander vorbei. Ein stummes oder tief abgesenktes Band
/// wird darum mit weiter gespreizten Polen und flacherem Plateau gerechnet.
///
/// Bei verschieden steilen Kanten haben beide Stufen dieselbe Spreizung in ihrer eigenen
/// Potenz, `x1^m1 = x2^m2 = κ` (M: 1,0222 und 1,0222 bei 12/48 dB/Okt). `κ` wird hier so
/// gewählt, dass das Filter das Gesetz an dessen tiefster Stelle trifft ((A); das Vorbild
/// rechnet etwas anders, siehe Bericht).
#[derive(Clone, Copy, Debug)]
pub struct Bandfaktor {
    pub bauart: Bauart,
    /// Hz
    pub von: f64,
    pub bis: f64,
    pub abtastrate: f64,
    unten: Option<Kantenbau>,
    oben: Option<Kantenbau>,
    regel: Regel,
}

impl Bandfaktor {
    pub fn neu(bauart: Bauart, von: f64, bis: f64, abtastrate: f64) -> Bandfaktor {
        let bis = bis.max(von * 1.000_001);
        let regel = match (bauart.unten, bauart.oben) {
            (Some(a), Some(b)) if a.m == b.m => {
                let m = a.m;
                let k = (bis / von).powf(0.5 * m);
                let b0 = (k / (1.0 + k)).powi(2);
                if m >= 2.0 {
                    Regel::Gleich { m, k, b0 }
                } else {
                    let (w1, w2) = Kantenbau::neu(m).flach.unwrap_or((1.0, 1.0));
                    Regel::Flach { m, w1, w2, b0 }
                }
            }
            (Some(a), Some(b)) => {
                // Extremum des Gesetzes H1·T2: m1·(1 + v) = m2·v·(1 + u), fallend in f
                let (m1, m2) = (a.m, b.m);
                let uv = |f: f64| ((f / von).powf(m1), (f / bis).powf(m2));
                let (mut lo, mut hi) = ((von / 8.0).ln(), (bis * 8.0).ln());
                for _ in 0..48 {
                    let mitte = 0.5 * (lo + hi);
                    let (u, v) = uv(mitte.exp());
                    if m1 * (1.0 + v) > m2 * v * (1.0 + u) { lo = mitte } else { hi = mitte }
                }
                let (u, v) = uv((0.5 * (lo + hi)).exp());
                let bm = u / (1.0 + u) / (1.0 + v);
                // (M) je ungleicher die Flanken, desto näher bleibt das Plateau am Zielwert:
                // 0,69 bei 24/48, 0,84 … 0,96 bei 12/48 dB/Okt, 0,25 bei gleichen Flanken
                let c = 1.0 - 0.75 * (m1.min(m2) / m1.max(m2)).powf(1.3);
                Regel::Ungleich { m1, m2, u, v, bm, c }
            }
            _ => Regel::Einfach,
        };
        Bandfaktor { bauart, von, bis, abtastrate, unten: bauart.unten.map(|k| Kantenbau::neu(k.m)), oben: bauart.oben.map(|k| Kantenbau::neu(k.m)), regel }
    }

    /// Polfrequenzen der beiden Kanten und Plateau zum Bandgain `g` (> 0).
    fn pole(&self, g: f64) -> (f64, f64, f64) {
        let (f1, f2) = (self.von, self.bis);
        if (g - 1.0).abs() < 1.0e-9 {
            return (f1, f2, g);
        }
        let plateau = |t: f64, anteil: f64| if g < 1.0 { g.max(anteil * t) } else { g };
        // positive Wurzel von a·x² + b·x + c, sonst `ersatz`
        let wurzel = |a: f64, b: f64, c: f64, ersatz: f64| {
            let x = if a.abs() < 1.0e-12 * b.abs().max(1.0e-300) {
                -c / b
            } else {
                let d = (b * b - 4.0 * a * c).max(0.0).sqrt();
                ((-b + d) / (2.0 * a)).max((-b - d) / (2.0 * a))
            };
            if x.is_finite() && x > 0.0 { x } else { ersatz }
        };
        match self.regel {
            Regel::Einfach => (f1, f2, g),
            Regel::Gleich { m, k, b0 } => {
                let t0 = 1.0 + (g - 1.0) * b0;
                let gam = plateau(t0, 0.25);
                let q = (gam * t0).sqrt();
                let ks = (1.0 - q) / (q - gam);
                let x = if ks.is_finite() && ks > 0.0 { (ks / k).powf(1.0 / m).clamp(0.25, 4.0) } else { 1.0 };
                (f1 / x, f2 * x, gam)
            }
            Regel::Flach { m, w1, w2, b0 } => {
                let t0 = 1.0 + (g - 1.0) * b0;
                let gam = plateau(t0, 0.25);
                let ln_rho = -gam.ln() / m;
                let (a, b) = ((2.0 * w1 * ln_rho).exp(), (2.0 * w2 * ln_rho).exp());
                let wab = (a * b).sqrt();
                let ks = wurzel(1.0 - t0 * wab, a + b - 2.0 * t0 * wab, a * b - t0 * wab, f2 / f1);
                let x = (ks / (f2 / f1)).sqrt().clamp(0.25, 4.0);
                (f1 / x, f2 * x, gam)
            }
            Regel::Ungleich { m1, m2, u, v, bm, c } => {
                let t = 1.0 + (g - 1.0) * bm;
                let gam = plateau(t, c);
                let kap = wurzel(u * (gam - t), (1.0 + u * v) * (1.0 - t), v * (1.0 / gam - t), 1.0).clamp(1.0e-3, 1.0e3);
                (f1 / kap.powf(1.0 / m1).clamp(0.25, 4.0), f2 * kap.powf(1.0 / m2).clamp(0.25, 4.0), gam)
            }
        }
    }

    /// Zahl der Abschnitte: untere Kante (ab Platz 0), obere Kante (ab Platz [`MAX_JE_KANTE`]).
    pub fn abschnitte(&self) -> (usize, usize) {
        (self.unten.map_or(0, |k| k.n), self.oben.map_or(0, |k| k.n))
    }

    /// Abschnitte zum Bandgain `gain` (linear; unter [`STUMM_GAIN`] zählt als stumm). Die der
    /// unteren Kante stehen ab Platz 0, die der oberen ab [`MAX_JE_KANTE`]; die Anzahl hängt
    /// nur von der Bauart ab ([`Bandfaktor::abschnitte`]). Hat das Band keine Kante, ist es
    /// eine reine Verstärkung, und der Aufrufer multipliziert mit `gain`.
    pub fn entwerfen(&self, gain: f64, aus: &mut [Koeff; MAX_ABSCHNITTE]) {
        let g = if gain.is_finite() { gain.max(STUMM_GAIN) } else { 1.0 };
        let (p1, p2, gam) = self.pole(g);
        let ln_g = gam.ln();
        let fs = self.abtastrate;
        let (erste, zweite) = aus.split_at_mut(MAX_JE_KANTE);
        if let Some(k) = &self.unten {
            k.koeff(p1, fs, -ln_g / k.m, Seite::Unten, erste);
        }
        if let Some(k) = &self.oben {
            k.koeff(p2, fs, -ln_g / k.m, if self.unten.is_some() { Seite::Oben } else { Seite::ObenAllein }, zweite);
        }
    }

    /// Betrag des Filters bei `f` Hz zum Bandgain `gain`. Für Tests und Anzeige.
    pub fn betrag(&self, gain: f64, f: f64) -> f64 {
        let mut ab = [Koeff::DURCHLASS; MAX_ABSCHNITTE];
        self.entwerfen(gain, &mut ab);
        let (nu, no) = self.abschnitte();
        if nu + no == 0 {
            return gain;
        }
        let (mut re, mut im) = (1.0, 0.0);
        for c in ab[..nu].iter().chain(&ab[MAX_JE_KANTE..MAX_JE_KANTE + no]) {
            let (a, b) = c.antwort(f, self.abtastrate);
            (re, im) = (re * a - im * b, re * b + im * a);
        }
        (re * re + im * im).sqrt()
    }
}

/// Betrag des dynamischen Bandfilters bei `f` ohne die Stauchung nahe der halben Abtastrate
/// (analog). Für Anzeige und Tests.
pub fn bandfaktor_soll(bauart: &Bauart, von: f64, bis: f64, gain: f64, f: f64) -> f64 {
    Bandfaktor::neu(*bauart, von, bis, 1.0e7).betrag(gain, f)
}

// ---------------------------------------------------------------------------
// Hilbert-Paar
// ---------------------------------------------------------------------------

/// Koeffizienten des Hilbert-Paars aus je vier Allpässen zweiter Ordnung (B: Olli Niemitalo,
/// „Hilbert transform“, yehar.com; 90° ± 0,7° von 0,002 bis 0,998 der halben Abtastrate).
const HILBERT_A: [f64; 4] = [0.692_387_8, 0.936_065_432_295_9, 0.988_229_522_686_0, 0.998_748_845_273_7];
const HILBERT_B: [f64; 4] = [0.402_192_116_242_6, 0.856_171_088_242_0, 0.972_290_954_565_1, 0.995_288_479_127_8];
const HILBERT_A2: [f64; 4] = [
    HILBERT_A[0] * HILBERT_A[0],
    HILBERT_A[1] * HILBERT_A[1],
    HILBERT_A[2] * HILBERT_A[2],
    HILBERT_A[3] * HILBERT_A[3],
];
const HILBERT_B2: [f64; 4] = [
    HILBERT_B[0] * HILBERT_B[0],
    HILBERT_B[1] * HILBERT_B[1],
    HILBERT_B[2] * HILBERT_B[2],
    HILBERT_B[3] * HILBERT_B[3],
];

/// Hüllkurve eines Kanals ohne Welligkeit: Betrag des analytischen Signals aus zwei
/// Allpassketten mit 90° Phasenunterschied. Ein Sinus mit der Spitze `A` ergibt `A`
/// (± 0,04 dB ab 50 Hz bei 48 kHz, Test `huellkurve_ohne_welligkeit`), darum moduliert die
/// Regelung einen Ton nicht mit seiner doppelten Frequenz.
#[derive(Clone, Copy, Debug, Default)]
pub struct Huellkurve {
    /// je Kette und Abschnitt: x[n−1], x[n−2], y[n−1], y[n−2]
    a: [[f64; 4]; 4],
    b: [[f64; 4]; 4],
    /// Kette A ist um ein Sample verzögert
    a_alt: f64,
}

impl Huellkurve {
    #[inline(always)]
    fn kette(z: &mut [[f64; 4]; 4], koeff2: &[f64; 4], x: f64) -> f64 {
        let mut v = x;
        for (s, &c) in z.iter_mut().zip(koeff2) {
            let y = c * (v + s[3]) - s[1];
            s[1] = s[0];
            s[0] = v;
            s[3] = s[2];
            s[2] = y;
            v = y;
        }
        v
    }

    /// Ein Sample; liefert die Hüllkurve (linear, ≥ 0).
    #[inline(always)]
    pub fn schritt(&mut self, x: f64) -> f64 {
        let a = Self::kette(&mut self.a, &HILBERT_A2, x);
        let b = Self::kette(&mut self.b, &HILBERT_B2, x);
        let h = (self.a_alt * self.a_alt + b * b).sqrt();
        self.a_alt = a;
        h
    }

    #[inline]
    pub fn still(&self) -> bool {
        self.a_alt.abs() < 1.0e-18
            && self.a.iter().all(|s| s.iter().all(|v| v.abs() < 1.0e-18))
            && self.b.iter().all(|s| s.iter().all(|v| v.abs() < 1.0e-18))
    }

    pub fn zuruecksetzen(&mut self) {
        *self = Huellkurve::default();
    }

    /// Gruppenlaufzeit des Hilbert-Paars bei `f` Hz in Samples (Mittel beider Ketten). Jeder
    /// Abschnitt ist ein Allpass `(c − z⁻²)/(1 − c·z⁻²)` mit `c = a²` und der Laufzeit
    /// `2·(1 − c²)/(1 − 2c·cos 2ω + c²)` (B: eigene Rechnung, Test `huellkurve_ohne_welligkeit`).
    pub fn laufzeit(f: f64, abtastrate: f64) -> f64 {
        let w2 = (2.0 * std::f64::consts::TAU * f.clamp(1.0, 0.49 * abtastrate) / abtastrate).cos();
        let kette = |koeff: &[f64; 4]| {
            koeff
                .iter()
                .map(|a| {
                    let c = a * a;
                    2.0 * (1.0 - c * c) / (1.0 - 2.0 * c * w2 + c * c)
                })
                .sum::<f64>()
        };
        0.5 * (kette(&HILBERT_A) + 1.0 + kette(&HILBERT_B))
    }
}

/// Stereo-gepaarte Hüllkurve (SSE2-vektorisierte Hilbert-Allpassketten für L & R).
#[derive(Clone, Copy, Debug, Default)]
pub struct HuellkurveStereo {
    /// je Abschnitt: [x[n-1], x[n-2], y[n-1], y[n-2]] als Stereo-Paar `[L, R]`
    a: [[[f64; 2]; 4]; 4],
    b: [[[f64; 2]; 4]; 4],
    a_alt: [f64; 2],
}

impl HuellkurveStereo {
    #[inline(always)]
    fn kette(z: &mut [[[f64; 2]; 4]; 4], koeff2: &[f64; 4], x: [f64; 2]) -> [f64; 2] {
        let mut v = x;
        for (s, &c) in z.iter_mut().zip(koeff2) {
            let y0 = c * (v[0] + s[3][0]) - s[1][0];
            let y1 = c * (v[1] + s[3][1]) - s[1][1];
            s[1] = s[0];
            s[0] = v;
            s[3] = s[2];
            s[2] = [y0, y1];
            v = [y0, y1];
        }
        v
    }

    /// Ein Stereo-Sample; liefert das Quadrat der Hüllkurve `[h_l², h_r²]` (spart `sqrt()`,
    /// wenn nur `max` oder `db_leistung` gebraucht wird).
    #[inline(always)]
    pub fn schritt_quadrat(&mut self, x: [f64; 2]) -> [f64; 2] {
        let a = Self::kette(&mut self.a, &HILBERT_A2, x);
        let b = Self::kette(&mut self.b, &HILBERT_B2, x);
        let q = [
            self.a_alt[0] * self.a_alt[0] + b[0] * b[0],
            self.a_alt[1] * self.a_alt[1] + b[1] * b[1],
        ];
        self.a_alt = a;
        q
    }

    /// Stufenweise Stereo-Allpasskette im Register über `ein.len() <= 32` Samples (bitgleich zu
    /// `schritt_quadrat`). Auf x86_64 mit AVX laufen Zweig A und B gemeinsam in `__m256d` mit
    /// 2-facher ILP-Entrollung über die `z⁻²`-Rekursion (kein FMA → 100 % IEEE-754-bitgleich!).
    #[inline]
    pub fn prozess_stueck_quadrat_mit_avx(&mut self, ein: &[[f64; 2]], aus: &mut [[f64; 2]], avx: bool) {
        #[cfg(target_arch = "x86_64")]
        if avx {
            unsafe { self.prozess_stueck_quadrat_avx(ein, aus) };
            return;
        }
        let _ = avx;
        self.prozess_stueck_quadrat(ein, aus);
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx")]
    unsafe fn prozess_stueck_quadrat_avx(&mut self, ein: &[[f64; 2]], aus: &mut [[f64; 2]]) {
        use std::arch::x86_64::*;
        let len = ein.len();
        debug_assert!(len <= 32 && aus.len() >= len);
        unsafe {
            let mut ab = [[0.0f64; 4]; 32];
            for i in 0..len {
                let x = ein[i];
                ab[i] = [x[0], x[1], x[0], x[1]];
            }
            let ptr = ab.as_mut_ptr() as *mut f64;
            for j in 0..4 {
                let ca = HILBERT_A2[j];
                let cb = HILBERT_B2[j];
                let vc = _mm256_set_pd(cb, cb, ca, ca);
                let sa = &mut self.a[j];
                let sb = &mut self.b[j];
                let mut x0 = _mm256_set_pd(sb[0][1], sb[0][0], sa[0][1], sa[0][0]);
                let mut x1 = _mm256_set_pd(sb[1][1], sb[1][0], sa[1][1], sa[1][0]);
                let mut y0 = _mm256_set_pd(sb[2][1], sb[2][0], sa[2][1], sa[2][0]);
                let mut y1 = _mm256_set_pd(sb[3][1], sb[3][0], sa[3][1], sa[3][0]);
                let mut i = 0usize;
                while i + 2 <= len {
                    let p0 = ptr.add(4 * i);
                    let p1 = ptr.add(4 * (i + 1));
                    let v0 = _mm256_loadu_pd(p0);
                    let v1 = _mm256_loadu_pd(p1);
                    let ny0 = _mm256_sub_pd(_mm256_mul_pd(vc, _mm256_add_pd(v0, y1)), x1);
                    let ny1 = _mm256_sub_pd(_mm256_mul_pd(vc, _mm256_add_pd(v1, y0)), x0);
                    _mm256_storeu_pd(p0, ny0);
                    _mm256_storeu_pd(p1, ny1);
                    x1 = v0;
                    x0 = v1;
                    y1 = ny0;
                    y0 = ny1;
                    i += 2;
                }
                if i < len {
                    let p0 = ptr.add(4 * i);
                    let v0 = _mm256_loadu_pd(p0);
                    let ny0 = _mm256_sub_pd(_mm256_mul_pd(vc, _mm256_add_pd(v0, y1)), x1);
                    _mm256_storeu_pd(p0, ny0);
                    x1 = x0;
                    x0 = v0;
                    y1 = y0;
                    y0 = ny0;
                }
                let mut tmp = [0.0f64; 4];
                _mm256_storeu_pd(tmp.as_mut_ptr(), x0);
                sa[0] = [tmp[0], tmp[1]];
                sb[0] = [tmp[2], tmp[3]];
                _mm256_storeu_pd(tmp.as_mut_ptr(), x1);
                sa[1] = [tmp[0], tmp[1]];
                sb[1] = [tmp[2], tmp[3]];
                _mm256_storeu_pd(tmp.as_mut_ptr(), y0);
                sa[2] = [tmp[0], tmp[1]];
                sb[2] = [tmp[2], tmp[3]];
                _mm256_storeu_pd(tmp.as_mut_ptr(), y1);
                sa[3] = [tmp[0], tmp[1]];
                sb[3] = [tmp[2], tmp[3]];
            }
            let mut a_alt = self.a_alt;
            for i in 0..len {
                let v = ab[i];
                aus[i] = [a_alt[0] * a_alt[0] + v[2] * v[2], a_alt[1] * a_alt[1] + v[3] * v[3]];
                a_alt = [v[0], v[1]];
            }
            self.a_alt = a_alt;
        }
    }

    #[inline]
    pub fn prozess_stueck_quadrat(&mut self, ein: &[[f64; 2]], aus: &mut [[f64; 2]]) {
        let len = ein.len();
        debug_assert!(len <= 32 && aus.len() >= len);
        let mut ta = [[0.0f64; 2]; 32];
        let mut tb = [[0.0f64; 2]; 32];
        ta[..len].copy_from_slice(ein);
        tb[..len].copy_from_slice(ein);
        for (s, &c) in self.a.iter_mut().zip(&HILBERT_A2) {
            let (mut x0_0, mut x0_1) = (s[0][0], s[0][1]);
            let (mut x1_0, mut x1_1) = (s[1][0], s[1][1]);
            let (mut y0_0, mut y0_1) = (s[2][0], s[2][1]);
            let (mut y1_0, mut y1_1) = (s[3][0], s[3][1]);
            for v in ta[..len].iter_mut() {
                let (v0, v1) = (v[0], v[1]);
                let (ny0, ny1) = (c * (v0 + y1_0) - x1_0, c * (v1 + y1_1) - x1_1);
                x1_0 = x0_0;
                x1_1 = x0_1;
                x0_0 = v0;
                x0_1 = v1;
                y1_0 = y0_0;
                y1_1 = y0_1;
                y0_0 = ny0;
                y0_1 = ny1;
                *v = [ny0, ny1];
            }
            s[0] = [x0_0, x0_1];
            s[1] = [x1_0, x1_1];
            s[2] = [y0_0, y0_1];
            s[3] = [y1_0, y1_1];
        }
        for (s, &c) in self.b.iter_mut().zip(&HILBERT_B2) {
            let (mut x0_0, mut x0_1) = (s[0][0], s[0][1]);
            let (mut x1_0, mut x1_1) = (s[1][0], s[1][1]);
            let (mut y0_0, mut y0_1) = (s[2][0], s[2][1]);
            let (mut y1_0, mut y1_1) = (s[3][0], s[3][1]);
            for v in tb[..len].iter_mut() {
                let (v0, v1) = (v[0], v[1]);
                let (ny0, ny1) = (c * (v0 + y1_0) - x1_0, c * (v1 + y1_1) - x1_1);
                x1_0 = x0_0;
                x1_1 = x0_1;
                x0_0 = v0;
                x0_1 = v1;
                y1_0 = y0_0;
                y1_1 = y0_1;
                y0_0 = ny0;
                y0_1 = ny1;
                *v = [ny0, ny1];
            }
            s[0] = [x0_0, x0_1];
            s[1] = [x1_0, x1_1];
            s[2] = [y0_0, y0_1];
            s[3] = [y1_0, y1_1];
        }
        let mut a_alt = self.a_alt;
        for i in 0..len {
            let bi = tb[i];
            aus[i] = [a_alt[0] * a_alt[0] + bi[0] * bi[0], a_alt[1] * a_alt[1] + bi[1] * bi[1]];
            a_alt = ta[i];
        }
        self.a_alt = a_alt;
    }

    #[inline(always)]
    pub fn schritt(&mut self, x: [f64; 2]) -> [f64; 2] {
        let q = self.schritt_quadrat(x);
        [q[0].sqrt(), q[1].sqrt()]
    }

    #[inline]
    pub fn still(&self) -> bool {
        self.a_alt[0].abs() < 1.0e-18
            && self.a_alt[1].abs() < 1.0e-18
            && self.a.iter().all(|s| s.iter().all(|p| p[0].abs() < 1.0e-18 && p[1].abs() < 1.0e-18))
            && self.b.iter().all(|s| s.iter().all(|p| p[0].abs() < 1.0e-18 && p[1].abs() < 1.0e-18))
    }

    pub fn zuruecksetzen(&mut self) {
        *self = HuellkurveStereo::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn betrag(abschnitte: &[Koeff], f: f64, fs: f64) -> (f64, f64) {
        let (mut re, mut im) = (1.0, 0.0);
        for c in abschnitte {
            let (a, b) = c.antwort(f, fs);
            (re, im) = (re * a - im * b, re * b + im * a);
        }
        ((re * re + im * im).sqrt(), im.atan2(re))
    }

    #[test]
    fn svf_folgt_seinen_koeffizienten() {
        // Tiefpass 1 kHz, Q 0,707: −3 dB an der Ecke, gemessen mit einem Sinus
        let fs = 48_000.0;
        let c = Koeff { g: g_von(1000.0, fs), k: std::f64::consts::SQRT_2, ch: 0.0, cb: 0.0, cl: 1.0 };
        let mut s = Svf::neu();
        s.setzen(&c);
        let mut spitze = 0.0f64;
        for i in 0..48_000 {
            let y = s.schritt((2.0 * PI * 1000.0 * i as f64 / fs).sin());
            if i > 24_000 {
                spitze = spitze.max(y.abs());
            }
        }
        assert!((20.0 * spitze.log10() + 3.0103).abs() < 0.01, "{spitze}");
        let (b, _) = betrag(&[c], 1000.0, fs);
        assert!((b - spitze).abs() < 1e-4);
        // Durchlass ist exakt
        let mut d = Svf::neu();
        for i in 0..100 {
            let x = (i as f64 * 0.37).sin();
            assert!((d.schritt(x) - x).abs() < 1e-15);
        }
    }

    #[test]
    fn kanten_ergaenzen_sich() {
        // Tiefpass + Vorzeichen · Hochpass = Allpass (Betrag 1), und der eigene Allpass hat
        // dieselbe Phase
        let fs = 192_000.0;
        for m in 1..=8u8 {
            let k = Kante { m: m as f64 };
            let (mut tp, mut hp, mut ap) = ([Koeff::DURCHLASS; MAX_JE_KANTE], [Koeff::DURCHLASS; MAX_JE_KANTE], [Koeff::DURCHLASS; MAX_JE_KANTE]);
            let nt = k.pass(false, 1000.0, fs, &mut tp);
            let nh = k.pass(true, 1000.0, fs, &mut hp);
            let na = k.allpass(1000.0, fs, &mut ap);
            assert_eq!(nt, k.abschnitte());
            for f in [20.0, 300.0, 900.0, 1000.0, 1100.0, 3000.0, 20_000.0] {
                let (bt, pt) = betrag(&tp[..nt], f, fs);
                let (bh, ph) = betrag(&hp[..nh], f, fs);
                let v = k.hochpass_vorzeichen();
                let (re, im) = (bt * pt.cos() + v * bh * ph.cos(), bt * pt.sin() + v * bh * ph.sin());
                let summe = (re * re + im * im).sqrt();
                assert!((summe - 1.0).abs() < 1e-9, "m {m} bei {f} Hz: Summe {summe}");
                let (ba, pa) = betrag(&ap[..na], f, fs);
                let d = (im.atan2(re) - pa).rem_euclid(2.0 * PI);
                assert!((ba - 1.0).abs() < 1e-9 && (d < 1e-6 || d > 2.0 * PI - 1e-6), "m {m} bei {f} Hz: Allpass {ba}, Phase {d}");
                // Flanke: an der Ecke −6 dB (Linkwitz-Riley) bzw. −3 dB (6 dB/Okt)
                if f == 1000.0 {
                    let soll = if m > 1 { 0.5 } else { std::f64::consts::FRAC_1_SQRT_2 };
                    assert!((bt - soll).abs() < 1e-9 && (bh - soll).abs() < 1e-9, "m {m}: {bt} {bh}");
                }
            }
            // Steilheit: eine Oktave über der Ecke 6·m dB je Oktave (weit oben gemessen)
            let (b1, _) = betrag(&tp[..nt], 4000.0, fs);
            let (b2, _) = betrag(&tp[..nt], 8000.0, fs);
            let steil = 20.0 * (b1 / b2).log10();
            let soll = 6.0 * k.weichen_m() as f64;
            assert!((steil - soll).abs() < 0.2 + 0.05 * m as f64, "m {m}: {steil} dB/Okt");
            // Butterworth derselben Steilheit: −3 dB an der Ecke, eine Oktave darüber
            // 1/√(1 + 2^(2m))
            for hoch in [false, true] {
                let n1 = k.butterworth(hoch, 1000.0, fs, &mut tp);
                let (b, _) = betrag(&tp[..n1], 1000.0, fs);
                assert!((b - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-9, "m {m}: {b}");
                let (b, _) = betrag(&tp[..n1], if hoch { 500.0 } else { 2000.0 }, fs);
                let soll = 1.0 / (1.0 + 4f64.powi(k.weichen_m() as i32)).sqrt();
                assert!((b / soll - 1.0).abs() < 0.01, "m {m}, hoch {hoch}: {b} statt {soll}");
            }
        }
    }

    #[test]
    fn weiche_rechnet_in_stufen_wie_das_vorbild() {
        // (M) Flanke in dB/Okt → Flanke, mit der das Vorbild im Modus „Minimal“ rechnet
        for (flanke, soll) in [(6.0, 1), (7.5, 1), (9.0, 2), (10.5, 2), (12.0, 2), (15.0, 2), (18.0, 4), (21.0, 4), (24.0, 4), (27.0, 4), (30.0, 6), (33.0, 6), (36.0, 6), (39.0, 6), (42.0, 8), (45.0, 8), (48.0, 8)] {
            assert_eq!(Kante::aus_flanke(flanke).weichen_m(), soll, "{flanke} dB/Okt");
        }
        assert_eq!(Kante::aus_flanke(f64::NAN).m, 4.0);
        assert_eq!(Kante::aus_flanke(100.0).m, 8.0);
        // das Gewicht des linearphasigen Modus ist stufenlos
        let k = Kante::aus_flanke(15.0);
        assert!((k.gewicht_tief(2000.0, 1000.0) - 1.0 / (1.0 + 2f64.powf(2.5))).abs() < 1e-12);
    }

    fn beide(m1: f64, m2: f64) -> Bauart {
        Bauart { unten: Some(Kante { m: m1 }), oben: Some(Kante { m: m2 }) }
    }

    #[test]
    fn bandfaktor_wie_das_vorbild() {
        // Betrag in dB bei 100, 200, 400, 632, 1000, 2000 und 4000 Hz, am Vorbild gemessen
        // (48 kHz, Band 200 Hz – 2 kHz). Diese Fälle schlugen vor der Umstellung fehl: stumm
        // lag 4,1 dB daneben, 6 dB/Okt 1,5 dB, 12/48 dB/Okt 3,2 dB, 18 dB/Okt 0,44 dB.
        let f = [100.0, 200.0, 400.0, 632.4555, 1000.0, 2000.0, 4000.0];
        let stumm = 0.0;
        let db = |x: f64| 10f64.powf(x / 20.0);
        #[rustfmt::skip]
        let faelle: [(f64, f64, f64, [f64; 7], f64); 9] = [
            (4.0, 4.0, db(-12.0), [-0.39, -4.07, -10.56, -11.50, -10.58, -4.07, -0.37], 0.07),
            (4.0, 4.0, stumm, [-0.97, -9.11, -27.46, -33.78, -27.56, -9.11, -0.91], 0.08),
            (2.0, 2.0, db(-30.0), [-2.81, -7.34, -12.63, -14.03, -12.66, -7.34, -2.73], 0.07),
            (1.0, 1.0, db(-24.0), [-1.68, -4.00, -6.26, -6.77, -6.26, -4.00, -1.63], 0.09),
            (3.0, 3.0, db(-24.0), [-1.19, -5.71, -15.33, -18.27, -15.37, -5.71, -1.14], 0.03),
            (2.5, 2.5, db(-12.0), [-1.22, -4.21, -8.45, -9.44, -8.47, -4.21, -1.18], 0.03),
            (1.5, 1.5, db(-12.0), [-1.29, -3.45, -6.03, -6.72, -6.05, -3.45, -1.26], 0.07),
            (2.0, 8.0, db(-12.0), [-1.44, -4.13, -7.99, -9.95, -10.98, -3.89, 0.04], 0.03),
            (5.5, 5.5, db(-12.0), [-0.17, -4.13, -11.44, -11.95, -11.45, -4.13, -0.15], 0.04),
        ];
        for (m1, m2, gain, soll, toleranz) in faelle {
            let e = Bandfaktor::neu(beide(m1, m2), 200.0, 2000.0, 48_000.0);
            for (f, soll) in f.iter().zip(soll) {
                let ist = 20.0 * e.betrag(gain, *f).log10();
                assert!((ist - soll).abs() < toleranz, "{m1}/{m2}, Gain {gain:.4} bei {f} Hz: {ist:.3} statt {soll} dB");
            }
        }
        // gerade Flanken ohne Begrenzung: die Bandmitte hat den Wert des Gesetzes, das Plateau
        // den Gain (eigene Nachrechnung)
        for m in [2.0, 4.0, 6.0, 8.0] {
            let e = Bandfaktor::neu(beide(m, m), 200.0, 2000.0, 768_000.0);
            for gain_db in [-9.0f64, -3.0, 6.0, 24.0] {
                let g = db(gain_db);
                let k = 10f64.powf(0.5 * m);
                let t0 = 1.0 + (g - 1.0) * (k / (1.0 + k)).powi(2);
                let mitte = e.betrag(g, (200.0f64 * 2000.0).sqrt());
                assert!((mitte / t0 - 1.0).abs() < 1e-3, "m {m}, {gain_db} dB: Mitte {mitte} statt {t0}");
            }
        }
    }

    #[test]
    fn bandfaktor_neutral_stetig_und_minimalphasig() {
        let fs = 48_000.0;
        let mut ab = [Koeff::DURCHLASS; MAX_ABSCHNITTE];
        let frequenzen = [50.0, 150.0, 200.0, 350.0, 632.0, 1200.0, 2000.0, 2700.0, 9000.0];
        let mut vorher: Option<[f64; 9]> = None;
        let mut sprung = (0.0, 0.0);
        let mut m = 1.0;
        while m <= 8.0 + 1e-9 {
            let bauart = beide(m, m);
            let e = Bandfaktor::neu(bauart, 200.0, 2000.0, fs);
            assert_eq!(e.abschnitte(), bauart.abschnitte());
            // neutral: Zähler gleich Nenner
            e.entwerfen(1.0, &mut ab);
            for c in &ab {
                assert!((c.ch - 1.0).abs() < 1e-12 && (c.cb - c.k).abs() < 1e-12 && (c.cl - 1.0).abs() < 1e-12, "m {m}: {c:?}");
            }
            // endlich, Nullstellen und Pole links (alle Koeffizienten positiv)
            for gain in [0.0, 1.0e-3, 0.03, 0.25, 0.7, 1.5, 4.0, 31.6] {
                e.entwerfen(gain, &mut ab);
                for c in &ab {
                    assert!(c.g.is_finite() && c.g > 0.0 && c.k.is_finite() && c.k > 0.0, "m {m}, {gain}: {c:?}");
                    assert!(c.ch.is_finite() && c.cb.is_finite() && c.cl.is_finite() && c.ch >= 0.0 && c.cb >= 0.0 && c.cl >= 0.0, "m {m}, {gain}: {c:?}");
                }
            }
            // stetig in der Flanke: ein Hundertstel mehr ändert den Betrag kaum
            let jetzt = frequenzen.map(|f| 20.0 * e.betrag(0.251, f).log10());
            if let Some(v) = vorher {
                for (a, b) in v.iter().zip(&jetzt) {
                    if (a - b).abs() > sprung.0 {
                        sprung = ((a - b).abs(), m);
                    }
                }
            }
            vorher = Some(jetzt);
            m += 0.01;
        }
        assert!(sprung.0 < 0.12, "größter Sprung {:.3} dB bei m = {:.2}", sprung.0, sprung.1);
    }

    #[test]
    fn einzelne_kanten_und_verschiedene_flanken() {
        let fs = 768_000.0;
        // einzelne Kante mit gerader Flanke: exakt die Stufe 1 ↔ Gain
        for m in [2.0f64, 4.0, 6.0, 8.0] {
            for gain_db in [-200.0f64, -24.0, -6.0, 0.0, 12.0] {
                let gain = if gain_db < -150.0 { STUMM_GAIN } else { 10f64.powf(gain_db / 20.0) };
                for unten in [true, false] {
                    let bauart = Bauart { unten: unten.then_some(Kante { m }), oben: (!unten).then_some(Kante { m }) };
                    let e = Bandfaktor::neu(bauart, 500.0, 500.0, fs);
                    for f in [20.0, 250.0, 500.0, 1000.0, 8000.0] {
                        let u = (f / 500.0f64).powf(m);
                        let soll = if unten { (1.0 + gain * u) / (1.0 + u) } else { (gain + u) / (1.0 + u) };
                        let b = e.betrag(gain, f);
                        assert!((b - soll).abs() < 2e-3 * soll.max(1e-3) + 1e-6, "{bauart:?} {gain_db} dB bei {f} Hz: {b} statt {soll}");
                    }
                }
            }
        }
        // verschiedene Flanken: beide Kanten mit derselben Spreizung in ihrer Potenz; das
        // Filter bleibt zwischen Gain und 0 dB (bis auf den kleinen Überschwinger der steilen
        // Kante, M am Vorbild: +0,04 dB)
        for (m1, m2) in [(2.0, 8.0), (8.0, 2.0), (4.0, 7.5), (3.0, 6.0), (1.0, 4.0)] {
            for (von, bis) in [(100.0, 6400.0), (1000.0, 2000.0)] {
                let e = Bandfaktor::neu(beide(m1, m2), von, bis, fs);
                for gain_db in [-200.0f64, -12.0, 12.0] {
                    let gain = if gain_db < -150.0 { 0.0 } else { 10f64.powf(gain_db / 20.0) };
                    for i in 0..300 {
                        let f = 5.0 * 2000f64.powf(i as f64 / 299.0);
                        let b = 20.0 * e.betrag(gain, f).log10();
                        let (tief, hoch) = (gain_db.clamp(-60.0, 0.0) - 1.0, gain_db.max(0.0) + 1.0);
                        assert!(b > tief && b < hoch, "{m1}/{m2} {von}-{bis} {gain_db} dB bei {f:.0} Hz: {b}");
                    }
                }
            }
        }
        // ohne Kante: reine Verstärkung
        let offen = Bandfaktor::neu(Bauart { unten: None, oben: None }, 30.0, 30_000.0, fs);
        assert_eq!(offen.abschnitte(), (0, 0));
        assert_eq!(offen.betrag(0.5, 1000.0), 0.5);
    }

    #[test]
    fn huellkurve_ohne_welligkeit() {
        let fs = 48_000.0;
        for (f, toleranz_db) in [(30.0, 0.08), (50.0, 0.05), (100.0, 0.05), (1000.0, 0.05), (10_000.0, 0.06), (20_000.0, 0.08)] {
            let mut h = Huellkurve::default();
            let (mut min, mut max) = (f64::MAX, 0.0f64);
            for i in 0..48_000 {
                let e = h.schritt(0.5 * (2.0 * PI * f * i as f64 / fs).sin());
                if i > 24_000 {
                    min = min.min(e);
                    max = max.max(e);
                }
            }
            let (a, b) = (20.0 * (min / 0.5).log10(), 20.0 * (max / 0.5).log10());
            assert!(a > -toleranz_db && b < toleranz_db, "{f} Hz: {a} … {b} dB");
        }
        // Stille bleibt Stille
        let mut h = Huellkurve::default();
        assert_eq!(h.schritt(0.0), 0.0);
        // Laufzeit: Ein Ton, der bei 0 einsetzt, erreicht die halbe Höhe um die Gruppenlaufzeit
        // später (grob; die Formel selbst ist die Ableitung der Phase)
        for f in [500.0, 1000.0, 4000.0] {
            let lauf = Huellkurve::laufzeit(f, fs);
            let mut h = Huellkurve::default();
            let mut halb = 0;
            for i in 0..2000 {
                if h.schritt((2.0 * PI * f * i as f64 / fs).sin()) >= 0.5 {
                    halb = i;
                    break;
                }
            }
            assert!((halb as f64 - lauf).abs() < 0.5 * lauf + 3.0, "{f} Hz: halbe Höhe nach {halb}, Laufzeit {lauf:.1}");
        }
        assert!((Huellkurve::laufzeit(1000.0, 48_000.0) / 48.0 - 0.29).abs() < 0.03);
    }
}
