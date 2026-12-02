//! Filterbausteine der Multiband-Dynamik: Abschnitt zweiter Ordnung, Kanten, das dynamische
//! Bandfilter des Modus „Dynamisch“ und das Hilbert-Paar des Detektors.
//!
//! ## Kanten
//! Eine Bandgrenze hat eine Flanke von 6 … 48 dB je Oktave, gerechnet in Schritten von 6
//! (`m = Flanke / 6`). Am Vorbild gemessen (M): Im Modus „Minimal“ ist eine Kante eine
//! Linkwitz-Riley-Weiche (zwei Butterworth-Filter der Ordnung `m/2` hintereinander, Tief- und
//! Hochpass in Phase, Summe ein Allpass). Die gibt es nur für gerades `m`: 18 dB/Okt rechnet
//! das Vorbild dort wie 24 (M: Betrag und Phase gleich), also runden die ungeraden Flanken ab
//! 18 dB/Okt in der Weiche auf die nächste gerade auf ((A) für 30 und 42). 6 dB/Okt ist die
//! Weiche erster Ordnung, deren Summe 1 ist (M: keine Phasendrehung). [`Kante`] beschreibt
//! das: Butterworth-Ordnung `n` und Vielfachheit `q` der Weiche.
//!
//! ## Das dynamische Bandfilter ([`Bandfaktor`])
//! Im Modus „Dynamisch“ wird das Signal nicht aufgeteilt. Jedes Band ist ein minimalphasiges
//! Filter, dessen Betrag dem einer Weiche mit dem Bandgain `g` gleicht (M: am Vorbild auf
//! 0,03 dB bei 24 bis 48 dB/Okt):
//!
//! ```text
//! gerade m:  |H| = 1 + (g − 1) · H1 · T2            mit T = 1 / (1 + (f/fc)^m), H = 1 − T
//! m = 1:     |H|² = 1 + (g² − 1) · H1 · T2          mit T = 1 / (1 + (f/fc)²)
//! ```
//!
//! Für ungerades `m` hat das Ziel des linearphasigen Modus (`(f/fc)^m`) keine rationale
//! Entsprechung. Das Filter rechnet dann je einen Durchgang der beiden benachbarten geraden
//! Flanken: `|H| = √(|H(m−1)| · |H(m+1)|)`, im Mittel also `6·m` dB je Oktave ((A); gegen das
//! Vorbild bei 18 dB/Okt 0,5 dB, siehe Bericht). 6 dB/Okt rechnet mit einem Filter erster
//! Ordnung je Kante (zweite Zeile).
//!
//! Bei `g = 1` ist Zähler gleich Nenner: Das Filter ist exakt neutral in Betrag und Phase.
//! Haben beide Kanten dieselbe Flanke, ist der Zähler ein Polynom zweiten Grades in
//! `t = f^(2n)` und lässt sich geschlossen in minimalphasige Abschnitte zerlegen (B: eigene
//! Herleitung, numerisch geprüft im Test `bandfaktor_trifft_das_ziel`): Die Pole bleiben die
//! Butterworth-Pole der beiden Kanten, **nur die Nullstellen wandern mit dem Gain**. Reelle
//! Wurzeln ergeben zwei Butterworth-Nullstellenkreise, komplexe (tiefe Absenkung eines schmalen
//! Bands) liegen beide auf dem Kreis der Bandmitte und sind gegen die Butterworth-Winkel
//! gedreht. Weil die Pole fest sind, ist die Rekursion von der Regelung unabhängig; moduliert
//! wird nur die Mischung der Zustände.
//!
//! Sind die Flanken der beiden Kanten verschieden, gibt es keine geschlossene Zerlegung (der
//! Zähler ist ein Polynom höheren Grades ohne Symmetrie). Zwei Stufen hintereinander (untere
//! Kante 1 → g, obere g → 1) wären jede für sich exakt, überschwingen aber, sobald das Band
//! tiefer abgesenkt wird, als seine Kanten auseinander liegen (gemessen: +1,4 dB über einem
//! stumm geschalteten Oktavband mit 12 und 48 dB/Okt). Darum rechnet das dynamische Filter ein
//! solches Band mit **einer** Flanke für beide Kanten, dem Mittel der beiden
//! ([`Bauart::dynamisch`], (A)). Detektor, Solo und die Modi „Linear“ und „Minimal“ halten
//! beide Flanken. Ein Band mit nur einer Kante ist immer exakt.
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
    d: Koeff,
    rest: u32,
    a1: f64,
    a2: f64,
    a3: f64,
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
        let mut s = Svf { c: Koeff::DURCHLASS, d: Koeff::DURCHLASS, rest: 0, a1: 0.0, a2: 0.0, a3: 0.0, s1: 0.0, s2: 0.0 };
        s.pole();
        s
    }

    #[inline]
    fn pole(&mut self) {
        self.a1 = 1.0 / (1.0 + self.c.g * (self.c.g + self.c.k));
        self.a2 = self.c.g * self.a1;
        self.a3 = self.c.g * self.a2;
    }

    /// Koeffizienten sofort setzen, Zustand bleibt.
    pub fn setzen(&mut self, c: &Koeff) {
        self.c = *c;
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
        self.d = Koeff { g: (c.g - self.c.g) / n, k: (c.k - self.c.k) / n, ch: (c.ch - self.c.ch) / n, cb: (c.cb - self.c.cb) / n, cl: (c.cl - self.c.cl) / n };
        self.rest = schritte;
    }

    pub fn zuruecksetzen(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }

    pub fn koeff(&self) -> &Koeff {
        &self.c
    }

    #[inline]
    pub fn schritt(&mut self, x: f64) -> f64 {
        if self.rest > 0 {
            self.rest -= 1;
            let d = self.d;
            self.c.ch += d.ch;
            self.c.cb += d.cb;
            self.c.cl += d.cl;
            if d.g != 0.0 || d.k != 0.0 {
                self.c.g += d.g;
                self.c.k += d.k;
                self.pole();
            }
        }
        let v3 = x - self.s2;
        let v1 = self.a1 * self.s1 + self.a2 * v3;
        let v2 = self.s2 + self.a2 * self.s1 + self.a3 * v3;
        self.s1 = 2.0 * v1 - self.s1;
        self.s2 = 2.0 * v2 - self.s2;
        // Hochpass = x − k·v1 − v2
        self.c.ch * (x - self.c.k * v1 - v2) + self.c.cb * v1 + self.c.cl * v2
    }

    /// Zustand unendlich oder keine Zahl? (Selbstheilung)
    #[inline]
    pub fn kaputt(&self) -> bool {
        !(self.s1.is_finite() && self.s2.is_finite())
    }
}

/// Eine Bandgrenze: Butterworth-Ordnung `n`, Vielfachheit `q` (2 = Linkwitz-Riley).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kante {
    /// Flanke / 6 dB je Oktave, 1 … 8
    pub m: u8,
}

impl Kante {
    /// Aus der Flanke in dB je Oktave (auf Schritte von 6 gerundet).
    pub fn aus_flanke(db_okt: f64) -> Kante {
        Kante { m: ((db_okt / 6.0).round() as i64).clamp(1, 8) as u8 }
    }

    /// `m` der Weiche: ungerade Flanken ab 18 dB/Okt runden auf die nächste gerade auf.
    #[inline]
    pub fn weichen_m(self) -> usize {
        let m = self.m as usize;
        if m >= 3 && m % 2 == 1 { m + 1 } else { m }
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

    /// Durchgänge des dynamischen Filters: Butterworth-Ordnung und ob der Durchgang mit dem
    /// Quadrat des Gains rechnet (nur 6 dB/Okt).
    #[inline]
    pub fn durchgaenge(self) -> ([(usize, bool); 2], usize) {
        let m = self.m as usize;
        if m == 1 {
            ([(1, true), (1, true)], 1)
        } else if m % 2 == 0 {
            ([(m / 2, false), (m / 2, false)], 2)
        } else {
            ([((m - 1) / 2, false), ((m + 1) / 2, false)], 2)
        }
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
    /// linearphasigen Modus gilt (M): `1 / (1 + (f/fc)^m)`.
    #[inline]
    pub fn gewicht_tief(self, f: f64, fc: f64) -> f64 {
        1.0 / (1.0 + (f / fc).powi(self.m as i32))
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

/// Bauart eines dynamischen Bandfilters: welche Kanten es hat und mit welcher Flanke. Ändert
/// sie sich, wird das Band neu aufgebaut (neutral gefahren, umgebaut, zurück).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bauart {
    /// untere Kante (`None`: das Band reicht bis 0 Hz)
    pub unten: Option<Kante>,
    /// obere Kante (`None`: das Band reicht bis ganz oben)
    pub oben: Option<Kante>,
}

impl Bauart {
    /// Beide Kanten vorhanden und gleich steil: geschlossene Zerlegung.
    pub fn exakt(&self) -> bool {
        matches!((self.unten, self.oben), (Some(a), Some(b)) if a == b)
    }

    /// Bauart, mit der das dynamische Filter rechnet: bei zwei verschiedenen Flanken beide
    /// Kanten mit dem Mittel (auf Schritte von 6 dB/Okt gerundet).
    pub fn dynamisch(&self) -> Bauart {
        match (self.unten, self.oben) {
            (Some(a), Some(b)) if a != b => {
                let k = Kante { m: (a.m + b.m).div_ceil(2) };
                Bauart { unten: Some(k), oben: Some(k) }
            }
            _ => *self,
        }
    }

    /// Zahl der Abschnitte des dynamischen Filters je Kanal
    pub fn abschnitte(&self) -> usize {
        let b = self.dynamisch();
        let zaehlen = |k: Kante, beide: bool| {
            let (d, anzahl) = k.durchgaenge();
            d[..anzahl].iter().map(|&(n, _)| if beide { 2 * (n / 2) + n % 2 } else { n / 2 + n % 2 }).sum::<usize>()
        };
        match (b.unten, b.oben) {
            (Some(a), Some(_)) => zaehlen(a, true),
            (Some(a), None) => zaehlen(a, false),
            (None, Some(a)) => zaehlen(a, false),
            (None, None) => 0,
        }
    }
}

/// Entwurf des dynamischen Bandfilters. Ohne Zustand und ohne Speicherreservierung.
#[derive(Clone, Copy, Debug)]
pub struct Bandfaktor {
    pub bauart: Bauart,
    /// Hz
    pub von: f64,
    pub bis: f64,
    pub abtastrate: f64,
}

impl Bandfaktor {
    /// Abschnitte zum Bandgain `gain` (linear, ≥ 0). Liefert die Anzahl; sie hängt nur von der
    /// Bauart ab. Hat das Band keine Kante, ist es eine reine Verstärkung: Anzahl 0, der
    /// Aufrufer multipliziert mit `gain`.
    pub fn entwerfen(&self, gain: f64, aus: &mut [Koeff; MAX_ABSCHNITTE]) -> usize {
        let gain = gain.max(0.0);
        let fs = self.abtastrate;
        let mut i = 0;
        let bauart = self.bauart.dynamisch();
        match (bauart.unten, bauart.oben) {
            (None, None) => {}
            (Some(a), Some(b)) if a == b => {
                // beide Kanten gleich: geschlossen. Zähler in t' = (f/f0)^(2n): t'² + c·t' + 1
                let (f1, f2) = (self.von, self.bis.max(self.von * 1.000_001));
                let f0 = (f1 * f2).sqrt();
                let (g1, g2) = (g_von(f1, fs), g_von(f2, fs));
                let (durch, anzahl) = a.durchgaenge();
                for &(ordnung, quadrat) in &durch[..anzahl] {
                    let n = ordnung as f64;
                    let gg = if quadrat { gain * gain } else { gain };
                    let kk = (f2 / f1).powf(n);
                    let c = gg * kk + 1.0 / kk;
                    // Nullstellen: Radius (bezogen auf f0) je Gruppe und Drehung gegen Butterworth
                    let (z1, z2, dreh) = if c >= 2.0 {
                        let rp = 0.5 * (c + (c * c - 4.0).sqrt());
                        let e = rp.powf(1.0 / (2.0 * n));
                        (1.0 / e, e, 0.0)
                    } else {
                        (1.0, 1.0, (0.5 * c).acos() / (2.0 * n))
                    };
                    // Verhältnis Nullstellenradius zu Polradius je Gruppe
                    let (v1, v2) = (z1 * f0 / f1, z2 * f0 / f2);
                    let (sd, cd) = dreh.sin_cos();
                    for j in 0..ordnung / 2 {
                        let (sw, cw) = winkel(ordnung, j).sin_cos();
                        // cos(w ± dreh)
                        let (c_plus, c_minus) = (cw * cd - sw * sd, cw * cd + sw * sd);
                        aus[i] = Koeff { g: g1, k: 2.0 * cw, ch: 1.0 / (v1 * v1), cb: 2.0 * c_plus / v1, cl: 1.0 };
                        aus[i + 1] = Koeff { g: g2, k: 2.0 * cw, ch: 1.0 / (v2 * v2), cb: 2.0 * c_minus / v2, cl: 1.0 };
                        i += 2;
                    }
                    if ordnung % 2 == 1 {
                        // die beiden reellen Pole (f1, f2) als ein Abschnitt um f0
                        let cz = if c >= 2.0 { z1 + z2 } else { 2.0 * cd };
                        aus[i] = Koeff { g: g_von(f0, fs), k: (f1 + f2) / f0, ch: 1.0, cb: cz, cl: 1.0 };
                        i += 1;
                    }
                }
            }
            (Some(a), None) => i += stufe(a, self.von, fs, gain, &mut aus[i..]),
            (None, Some(b)) => i += stufe_unten(b, self.bis, fs, gain, &mut aus[i..]),
            // nach `dynamisch()` haben zwei Kanten dieselbe Flanke
            (Some(_), Some(_)) => {}
        }
        i
    }
}

/// Winkel des Polpaars `j` eines Butterworth-Filters der Ordnung `n` von der negativen
/// reellen Achse.
#[inline]
fn winkel(n: usize, j: usize) -> f64 {
    0.5 * PI - PI * (2 * j + 1) as f64 / (2.0 * n as f64)
}

/// Stufe an einer Kante: 1 unterhalb, `gain` oberhalb.
fn stufe(k: Kante, fc: f64, fs: f64, gain: f64, aus: &mut [Koeff]) -> usize {
    let g = g_von(fc, fs);
    let (durch, anzahl) = k.durchgaenge();
    let mut i = 0;
    for &(n, quadrat) in &durch[..anzahl] {
        let gg = if quadrat { gain * gain } else { gain };
        // w = Polradius / Nullstellenradius
        let w = gg.powf(1.0 / (2.0 * n as f64));
        for j in 0..n / 2 {
            let kd = 2.0 * winkel(n, j).cos();
            aus[i] = Koeff { g, k: kd, ch: w * w, cb: kd * w, cl: 1.0 };
            i += 1;
        }
        if n % 2 == 1 {
            // (w·s + 1)/(s + 1), erweitert mit (s + 1)
            aus[i] = Koeff { g, k: 2.0, ch: w, cb: 1.0 + w, cl: 1.0 };
            i += 1;
        }
    }
    i
}

/// Stufe an einer Kante: `gain` unterhalb, 1 oberhalb.
fn stufe_unten(k: Kante, fc: f64, fs: f64, gain: f64, aus: &mut [Koeff]) -> usize {
    let g = g_von(fc, fs);
    let (durch, anzahl) = k.durchgaenge();
    let mut i = 0;
    for &(n, quadrat) in &durch[..anzahl] {
        let gg = if quadrat { gain * gain } else { gain };
        let z = gg.powf(1.0 / (2.0 * n as f64));
        for j in 0..n / 2 {
            let kd = 2.0 * winkel(n, j).cos();
            aus[i] = Koeff { g, k: kd, ch: 1.0, cb: kd * z, cl: z * z };
            i += 1;
        }
        if n % 2 == 1 {
            aus[i] = Koeff { g, k: 2.0, ch: 1.0, cb: 1.0 + z, cl: z };
            i += 1;
        }
    }
    i
}

/// Betrag, den das dynamische Bandfilter bei `f` haben soll (analog, ohne Stauchung nahe
/// Nyquist). Für Anzeige und Tests.
pub fn bandfaktor_soll(bauart: &Bauart, von: f64, bis: f64, gain: f64, f: f64) -> f64 {
    let bauart = bauart.dynamisch();
    let Some(k) = bauart.unten.or(bauart.oben) else { return gain };
    let (durch, anzahl) = k.durchgaenge();
    let mut betrag = 1.0;
    for &(n, quadrat) in &durch[..anzahl] {
        let tief = |fc: f64| 1.0 / (1.0 + (f / fc).powi(2 * n as i32));
        let gewicht = bauart.unten.map_or(1.0, |_| 1.0 - tief(von)) * bauart.oben.map_or(1.0, |_| tief(bis));
        let gg = if quadrat { gain * gain } else { gain };
        betrag *= (1.0 + (gg - 1.0) * gewicht).max(0.0).sqrt();
    }
    betrag
}

// ---------------------------------------------------------------------------
// Hilbert-Paar
// ---------------------------------------------------------------------------

/// Koeffizienten des Hilbert-Paars aus je vier Allpässen zweiter Ordnung (B: Olli Niemitalo,
/// „Hilbert transform“, yehar.com; 90° ± 0,7° von 0,002 bis 0,998 der halben Abtastrate).
const HILBERT_A: [f64; 4] = [0.692_387_8, 0.936_065_432_295_9, 0.988_229_522_686_0, 0.998_748_845_273_7];
const HILBERT_B: [f64; 4] = [0.402_192_116_242_6, 0.856_171_088_242_0, 0.972_290_954_565_1, 0.995_288_479_127_8];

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
    #[inline]
    fn kette(z: &mut [[f64; 4]; 4], koeff: &[f64; 4], x: f64) -> f64 {
        let mut v = x;
        for (s, a) in z.iter_mut().zip(koeff) {
            let y = a * a * (v + s[3]) - s[1];
            s[1] = s[0];
            s[0] = v;
            s[3] = s[2];
            s[2] = y;
            v = y;
        }
        v
    }

    /// Ein Sample; liefert die Hüllkurve (linear, ≥ 0).
    #[inline]
    pub fn schritt(&mut self, x: f64) -> f64 {
        let a = Self::kette(&mut self.a, &HILBERT_A, x);
        let b = Self::kette(&mut self.b, &HILBERT_B, x);
        let h = (self.a_alt * self.a_alt + b * b).sqrt();
        self.a_alt = a;
        h
    }

    pub fn zuruecksetzen(&mut self) {
        *self = Huellkurve::default();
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
            let k = Kante { m };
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
        }
    }

    #[test]
    fn bandfaktor_trifft_das_ziel() {
        // hohe Abtastrate: die Stauchung der bilinearen Abbildung spielt keine Rolle
        let fs = 768_000.0;
        let mut ab = [Koeff::DURCHLASS; MAX_ABSCHNITTE];
        for m in 1..=8u8 {
            for (von, bis) in [(200.0, 2000.0), (1000.0, 1500.0), (800.0, 850.0)] {
                for gain_db in [-200.0f64, -30.0, -12.0, -3.0, 0.0, 6.0, 30.0] {
                    let gain = if gain_db < -150.0 { 0.0 } else { 10f64.powf(gain_db / 20.0) };
                    let bauart = Bauart { unten: Some(Kante { m }), oben: Some(Kante { m }) };
                    let e = Bandfaktor { bauart, von, bis, abtastrate: fs };
                    let n = e.entwerfen(gain, &mut ab);
                    assert_eq!(n, bauart.abschnitte());
                    for i in 0..200 {
                        let f = 10.0 * 800f64.powf(i as f64 / 199.0);
                        let (b, ph) = betrag(&ab[..n], f, fs);
                        let soll = bandfaktor_soll(&bauart, von, bis, gain, f);
                        assert!((b - soll).abs() < 1e-3 * soll.max(1e-3) + 1e-6, "m {m} {von}-{bis} {gain_db} dB bei {f:.0} Hz: {b} statt {soll}");
                        if gain_db == 0.0 {
                            assert!((b - 1.0).abs() < 1e-12 && ph.abs() < 1e-12, "neutral: {b} {ph}");
                        }
                    }
                    // alle Koeffizienten endlich und die Nullstellen minimalphasig
                    for c in &ab[..n] {
                        assert!(c.ch.is_finite() && c.cb.is_finite() && c.cl.is_finite() && c.ch >= 0.0 && c.cb >= 0.0 && c.cl >= 0.0, "{c:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn stufen_und_verschiedene_flanken() {
        let fs = 768_000.0;
        let mut ab = [Koeff::DURCHLASS; MAX_ABSCHNITTE];
        // einzelne Kanten: exakt
        for m in 1..=8u8 {
            for gain_db in [-200.0f64, -24.0, -6.0, 0.0, 12.0] {
                let gain = if gain_db < -150.0 { 0.0 } else { 10f64.powf(gain_db / 20.0) };
                for bauart in [Bauart { unten: Some(Kante { m }), oben: None }, Bauart { unten: None, oben: Some(Kante { m }) }] {
                    let e = Bandfaktor { bauart, von: 500.0, bis: 500.0, abtastrate: fs };
                    let n = e.entwerfen(gain, &mut ab);
                    assert_eq!(n, bauart.abschnitte());
                    for f in [20.0, 250.0, 500.0, 1000.0, 8000.0] {
                        let (b, _) = betrag(&ab[..n], f, fs);
                        let soll = bandfaktor_soll(&bauart, 500.0, 500.0, gain, f);
                        assert!((b - soll).abs() < 1e-3 * soll.max(1e-3) + 1e-6, "{bauart:?} {gain_db} dB bei {f} Hz: {b} statt {soll}");
                    }
                }
            }
        }
        // verschiedene Flanken: beide Kanten mit dem Mittel, exakt und nie über dem größeren
        // von Bandgain und 0 dB, auch schmal und stumm
        let bauart = Bauart { unten: Some(Kante { m: 2 }), oben: Some(Kante { m: 8 }) };
        assert_eq!(bauart.dynamisch(), Bauart { unten: Some(Kante { m: 5 }), oben: Some(Kante { m: 5 }) });
        assert_eq!(Bauart { unten: Some(Kante { m: 4 }), oben: None }.dynamisch(), Bauart { unten: Some(Kante { m: 4 }), oben: None });
        for (von, bis) in [(100.0, 6400.0), (1000.0, 2000.0)] {
            let e = Bandfaktor { bauart, von, bis, abtastrate: fs };
            for gain_db in [-200.0f64, -12.0, 12.0] {
                let gain = if gain_db < -150.0 { 0.0 } else { 10f64.powf(gain_db / 20.0) };
                let n = e.entwerfen(gain, &mut ab);
                assert_eq!(n, bauart.dynamisch().abschnitte());
                for i in 0..300 {
                    let f = 5.0 * 2000f64.powf(i as f64 / 299.0);
                    let (b, _) = betrag(&ab[..n], f, fs);
                    assert!(b <= gain.max(1.0) + 1e-6 && b >= gain.min(1.0) - 1e-6, "{von}-{bis} {gain_db} dB bei {f:.0} Hz: {b}");
                    let soll = bandfaktor_soll(&bauart, von, bis, gain, f);
                    assert!((b - soll).abs() < 1e-3 * soll.max(1e-3) + 1e-6, "{von}-{bis} {gain_db} dB bei {f:.0} Hz: {b} statt {soll}");
                }
            }
        }
        // ohne Kante: reine Verstärkung
        assert_eq!(Bandfaktor { bauart: Bauart { unten: None, oben: None }, von: 30.0, bis: 30_000.0, abtastrate: fs }.entwerfen(0.5, &mut ab), 0);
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
    }
}
