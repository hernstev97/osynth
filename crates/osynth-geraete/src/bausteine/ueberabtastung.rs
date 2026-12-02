//! Überabtastung 2×, 4× und 8× für nichtlineare Stufen (Sättigung, Clipper, später Limiter).
//!
//! Eine Nichtlinearität erzeugt Obertöne oberhalb der halben Abtastrate, die als Aliasing ins
//! Nutzband zurückfalten. Rechnet man sie bei der 2- oder 4-fachen Rate, landen die Obertöne
//! zuerst oberhalb des Nutzbands und werden vom Halbband-Filter entfernt, bevor wieder
//! heruntergetastet wird.
//!
//! ## Zwei Filterfamilien
//!
//! | | [`Hoch2`], [`Runter2`], [`Hoch4`], [`Runter4`], [`Hoch8`], [`Runter8`] | [`Hoch2Fir`], [`Runter2Fir`] |
//! |---|---|---|
//! | Bauart | Polyphasen-IIR-Halbband aus zwei Allpass-Zweigen (elliptisch) | Halbband-FIR, Kaiser-Fenster |
//! | Phase | minimalphasig-artig: frequenzabhängige Laufzeit | linear: reine Verzögerung |
//! | Latenz | keine gemeldete Latenz; Laufzeit bei tiefen Frequenzen wenige Samples, steigt zur Bandkante ([`gruppenlaufzeit_iir`]) | fest `(N − 1) / 2` Samples der hohen Rate je Filter ([`Hoch2Fir::latenz`]) |
//! | Kosten | wenige Allpässe je Sample | `N / 2` Multiplikationen je Sample |
//!
//! ## Welche wofür (Begründung)
//!
//! * **Ohne Latenz (IIR):** Der Kompressor soll 0 Samples Latenz melden. Dafür taugt nur die
//!   IIR-Variante. Ihr Preis ist eine frequenzabhängige Laufzeit. Zwei Wege machen das
//!   unschädlich: (a) Die Nichtlinearität rechnet nur den **Zusatz** (Obertöne), der zum
//!   ungefilterten Signal addiert wird; das Nutzsignal selbst läuft dann durch kein Filter,
//!   und eine um Bruchteile einer Millisekunde verspätete Oberwelle ist nicht hörbar.
//!   (b) Läuft das ganze Signal durch die Filter (Clipper), läuft der trockene Weg durch
//!   dieselben Filter, sonst gäbe es beim Mischen einen Kammfilter.
//! * **Linearphasig (FIR):** Wo ohnehin Latenz gemeldet wird (Limiter mit Vorausschau,
//!   linearphasige Betriebsarten), ist die reine Verzögerung die sauberere Wahl: kein
//!   Phasengang, der trockene Weg wird nur verzögert. Linearphasige Filter schwingen dafür vor.
//!
//! Die Koeffizienten der IIR-Halbbänder folgen dem öffentlich beschriebenen Entwurf für
//! elliptische Polyphasen-Halbbandfilter (Valenzuela und Constantinides 1983; die freie
//! Bibliothek HIIR von Laurent de Soras rechnet genauso). Sperrdämpfung und Welligkeit sind in
//! den Tests dieses Moduls **gemessen**, nicht nur behauptet.
//!
//! ## Echtzeit
//! Die IIR-Filter reservieren nie. Die FIR-Filter reservieren beim Anlegen, danach nicht mehr.
use std::f64::consts::PI;

/// Höchste Zahl von Allpass-Koeffizienten je Halbband-Filter.
pub const MAX_KOEFF: usize = 12;

/// Entwurf eines elliptischen Polyphasen-IIR-Halbbands: `anzahl` Allpass-Koeffizienten,
/// `uebergang` = Breite des Übergangsbands bezogen auf die hohe Abtastrate (0 … 0,5; das
/// Durchlassband reicht bis `0,25 − uebergang / 2`, das Sperrband beginnt bei
/// `0,25 + uebergang / 2`).
#[derive(Clone, Copy, Debug)]
pub struct Halbband {
    koeff: [f64; MAX_KOEFF],
    n: usize,
}

impl Halbband {
    pub fn neu(anzahl: usize, uebergang: f64) -> Halbband {
        let n = anzahl.clamp(1, MAX_KOEFF);
        let (k, q) = uebergangs_parameter(uebergang.clamp(1.0e-4, 0.499));
        let ordnung = (n * 2 + 1) as f64;
        let mut koeff = [0.0; MAX_KOEFF];
        for (i, c) in koeff.iter_mut().enumerate().take(n) {
            *c = koeffizient(i, k, q, ordnung);
        }
        Halbband { koeff, n }
    }

    /// Erste Stufe (1× ↔ 2×): Durchlass bis 20 kHz schon bei 44,1 kHz, Sperrdämpfung über
    /// 100 dB (gemessen im Test `sperrdaempfung_und_durchlass`).
    pub fn stufe1() -> Halbband {
        Halbband::neu(8, 0.046)
    }

    /// Zweite Stufe (2× ↔ 4×): Das Nutzband ist hier nur noch ein Viertel der Rate, das
    /// Übergangsband darf breit sein; wenige Koeffizienten reichen für über 100 dB.
    pub fn stufe2() -> Halbband {
        Halbband::neu(4, 0.25)
    }

    /// Dritte Stufe (4× ↔ 8×): Nutzband ein Achtel der Rate.
    pub fn stufe3() -> Halbband {
        Halbband::neu(3, 0.375)
    }

    pub fn koeffizienten(&self) -> &[f64] {
        &self.koeff[..self.n]
    }

    /// Übertragungsfunktion des Halbband-Tiefpasses bei der normierten Frequenz `f`
    /// (0 … 0,5, bezogen auf die hohe Rate): `H(z) = ½ · (A0(z²) + z⁻¹ · A1(z²))`.
    pub fn antwort(&self, f: f64) -> (f64, f64) {
        let w = 2.0 * PI * f;
        // z^-2 und z^-1 als komplexe Zahlen
        let (z2r, z2i) = ((2.0 * w).cos(), -(2.0 * w).sin());
        let mut zweige = [(1.0, 0.0), (w.cos(), -w.sin())];
        for (i, &a) in self.koeffizienten().iter().enumerate() {
            // (a + z^-2) / (1 + a z^-2)
            let (nr, ni) = (a + z2r, z2i);
            let (dr, di) = (1.0 + a * z2r, a * z2i);
            let d = dr * dr + di * di;
            let (qr, qi) = ((nr * dr + ni * di) / d, (ni * dr - nr * di) / d);
            let (zr, zi) = zweige[i % 2];
            zweige[i % 2] = (zr * qr - zi * qi, zr * qi + zi * qr);
        }
        (0.5 * (zweige[0].0 + zweige[1].0), 0.5 * (zweige[0].1 + zweige[1].1))
    }

    /// Betrag der Übertragungsfunktion in dB.
    pub fn betrag_db(&self, f: f64) -> f64 {
        let (r, i) = self.antwort(f);
        10.0 * (r * r + i * i).max(1.0e-40).log10()
    }
}

fn uebergangs_parameter(uebergang: f64) -> (f64, f64) {
    let mut k = ((1.0 - uebergang * 2.0) * PI / 4.0).tan();
    k *= k;
    let kk = (1.0 - k * k).powf(0.25);
    let e = 0.5 * (1.0 - kk) / (1.0 + kk);
    let e4 = e.powi(4);
    let q = e * (1.0 + e4 * (2.0 + e4 * (15.0 + 150.0 * e4)));
    (k, q)
}

fn koeffizient(index: usize, k: f64, q: f64, ordnung: f64) -> f64 {
    let c = (index + 1) as f64;
    // Zähler und Nenner sind schnell konvergierende Theta-Reihen
    let mut zaehler = 0.0;
    let mut vz = 1.0;
    for i in 0..64 {
        let glied = q.powi(i * (i + 1)) * (((i * 2 + 1) as f64) * c * PI / ordnung).sin() * vz;
        zaehler += glied;
        vz = -vz;
        if glied.abs() < 1.0e-100 {
            break;
        }
    }
    zaehler *= q.powf(0.25);
    let mut nenner = 0.0;
    let mut vz = -1.0;
    for i in 1..64 {
        let glied = q.powi(i * i) * ((i as f64) * 2.0 * c * PI / ordnung).cos() * vz;
        nenner += glied;
        vz = -vz;
        if glied.abs() < 1.0e-100 {
            break;
        }
    }
    nenner += 0.5;
    let mut ww = zaehler / nenner;
    ww *= ww;
    let x = ((1.0 - ww * k) * (1.0 - ww / k)).sqrt() / (1.0 + ww);
    (1.0 - x) / (1.0 + x)
}

/// Zustand der beiden Allpass-Zweige eines Halbbands (je Koeffizient ein Allpass erster
/// Ordnung bei der niedrigen Rate: `y[n] = a · (x[n] − y[n−1]) + x[n−1]`).
#[derive(Clone, Copy, Debug)]
struct Zweige {
    x: [f64; MAX_KOEFF],
    y: [f64; MAX_KOEFF],
}

impl Zweige {
    const NULL: Zweige = Zweige { x: [0.0; MAX_KOEFF], y: [0.0; MAX_KOEFF] };

    /// `ein[0]` durch die Allpässe mit geradem Index, `ein[1]` durch die mit ungeradem.
    #[inline(always)]
    fn schritt(&mut self, h: &Halbband, ein: [f64; 2]) -> [f64; 2] {
        let mut s = ein;
        for i in 0..h.n {
            let z = i & 1;
            let y = h.koeff[i] * (s[z] - self.y[i]) + self.x[i];
            self.x[i] = s[z];
            self.y[i] = y;
            s[z] = y;
        }
        s
    }

    /// Reste unterhalb der Hörbarkeit löschen (Schutz vor Denormalen ohne FTZ/DAZ).
    #[inline]
    fn beruhigen(&mut self) {
        for v in self.x.iter_mut().chain(self.y.iter_mut()) {
            if v.abs() < 1.0e-30 {
                *v = 0.0;
            }
        }
    }
}

/// Aufwärtstaster 1× → 2× (IIR, ohne Latenz). Durchlassverstärkung 1.
#[derive(Clone, Copy, Debug)]
pub struct Hoch2 {
    h: Halbband,
    z: Zweige,
}

impl Hoch2 {
    pub fn neu(h: Halbband) -> Hoch2 {
        Hoch2 { h, z: Zweige::NULL }
    }

    /// Ein Sample der niedrigen Rate → zwei Samples der hohen Rate (zeitlich geordnet).
    #[inline(always)]
    pub fn schritt(&mut self, x: f64) -> [f64; 2] {
        self.z.schritt(&self.h, [x, x])
    }

    pub fn zuruecksetzen(&mut self) {
        self.z = Zweige::NULL;
    }

    pub fn beruhigen(&mut self) {
        self.z.beruhigen();
    }
}

/// Abwärtstaster 2× → 1× (IIR, ohne Latenz). Durchlassverstärkung 1.
#[derive(Clone, Copy, Debug)]
pub struct Runter2 {
    h: Halbband,
    z: Zweige,
}

impl Runter2 {
    pub fn neu(h: Halbband) -> Runter2 {
        Runter2 { h, z: Zweige::NULL }
    }

    /// Zwei Samples der hohen Rate (zeitlich geordnet) → ein Sample der niedrigen Rate.
    #[inline(always)]
    pub fn schritt(&mut self, x: [f64; 2]) -> f64 {
        // H(z) = ½ (A0(z²) + z⁻¹ A1(z²)): das spätere Sample durch A0, das frühere durch A1
        let s = self.z.schritt(&self.h, [x[1], x[0]]);
        0.5 * (s[0] + s[1])
    }

    pub fn zuruecksetzen(&mut self) {
        self.z = Zweige::NULL;
    }

    pub fn beruhigen(&mut self) {
        self.z.beruhigen();
    }
}

/// Aufwärtstaster 1× → 4× aus [`Halbband::stufe1`] und [`Halbband::stufe2`].
#[derive(Clone, Copy, Debug)]
pub struct Hoch4 {
    a: Hoch2,
    b: Hoch2,
}

impl Default for Hoch4 {
    fn default() -> Self {
        Hoch4::neu()
    }
}

impl Hoch4 {
    pub fn neu() -> Hoch4 {
        Hoch4 { a: Hoch2::neu(Halbband::stufe1()), b: Hoch2::neu(Halbband::stufe2()) }
    }

    #[inline(always)]
    pub fn schritt(&mut self, x: f64) -> [f64; 4] {
        let [u0, u1] = self.a.schritt(x);
        let [v0, v1] = self.b.schritt(u0);
        let [v2, v3] = self.b.schritt(u1);
        [v0, v1, v2, v3]
    }

    pub fn zuruecksetzen(&mut self) {
        self.a.zuruecksetzen();
        self.b.zuruecksetzen();
    }

    pub fn beruhigen(&mut self) {
        self.a.beruhigen();
        self.b.beruhigen();
    }
}

/// Abwärtstaster 4× → 1×.
#[derive(Clone, Copy, Debug)]
pub struct Runter4 {
    a: Runter2,
    b: Runter2,
}

impl Default for Runter4 {
    fn default() -> Self {
        Runter4::neu()
    }
}

impl Runter4 {
    pub fn neu() -> Runter4 {
        Runter4 { a: Runter2::neu(Halbband::stufe1()), b: Runter2::neu(Halbband::stufe2()) }
    }

    #[inline(always)]
    pub fn schritt(&mut self, x: [f64; 4]) -> f64 {
        let u0 = self.b.schritt([x[0], x[1]]);
        let u1 = self.b.schritt([x[2], x[3]]);
        self.a.schritt([u0, u1])
    }

    pub fn zuruecksetzen(&mut self) {
        self.a.zuruecksetzen();
        self.b.zuruecksetzen();
    }

    pub fn beruhigen(&mut self) {
        self.a.beruhigen();
        self.b.beruhigen();
    }
}

/// Aufwärtstaster 1× → 8× (drei Halbband-Stufen).
#[derive(Clone, Copy, Debug)]
pub struct Hoch8 {
    a: Hoch4,
    b: Hoch2,
}

impl Default for Hoch8 {
    fn default() -> Self {
        Hoch8::neu()
    }
}

impl Hoch8 {
    pub fn neu() -> Hoch8 {
        Hoch8 { a: Hoch4::neu(), b: Hoch2::neu(Halbband::stufe3()) }
    }

    #[inline(always)]
    pub fn schritt(&mut self, x: f64) -> [f64; 8] {
        let u = self.a.schritt(x);
        let mut aus = [0.0; 8];
        for (i, v) in u.into_iter().enumerate() {
            let [p, q] = self.b.schritt(v);
            aus[2 * i] = p;
            aus[2 * i + 1] = q;
        }
        aus
    }

    pub fn zuruecksetzen(&mut self) {
        self.a.zuruecksetzen();
        self.b.zuruecksetzen();
    }

    pub fn beruhigen(&mut self) {
        self.a.beruhigen();
        self.b.beruhigen();
    }
}

/// Abwärtstaster 8× → 1×.
#[derive(Clone, Copy, Debug)]
pub struct Runter8 {
    a: Runter4,
    b: Runter2,
}

impl Default for Runter8 {
    fn default() -> Self {
        Runter8::neu()
    }
}

impl Runter8 {
    pub fn neu() -> Runter8 {
        Runter8 { a: Runter4::neu(), b: Runter2::neu(Halbband::stufe3()) }
    }

    #[inline(always)]
    pub fn schritt(&mut self, x: [f64; 8]) -> f64 {
        let mut u = [0.0; 4];
        for (i, v) in u.iter_mut().enumerate() {
            *v = self.b.schritt([x[2 * i], x[2 * i + 1]]);
        }
        self.a.schritt(u)
    }

    pub fn zuruecksetzen(&mut self) {
        self.a.zuruecksetzen();
        self.b.zuruecksetzen();
    }

    pub fn beruhigen(&mut self) {
        self.a.beruhigen();
        self.b.beruhigen();
    }
}

/// Laufzeit (Gruppenlaufzeit) eines Halbband-Tiefpasses in Samples der **hohen** Rate bei der
/// normierten Frequenz `f` (bezogen auf die hohe Rate), numerisch aus der Phase.
pub fn gruppenlaufzeit_iir(h: &Halbband, f: f64) -> f64 {
    let d = 1.0e-5;
    let phase = |f: f64| {
        let (r, i) = h.antwort(f);
        i.atan2(r)
    };
    let mut dp = phase(f + d) - phase(f - d);
    while dp > PI {
        dp -= 2.0 * PI;
    }
    while dp < -PI {
        dp += 2.0 * PI;
    }
    -dp / (2.0 * PI * 2.0 * d)
}

/// Laufzeit des Rundwegs 1× → 2× → 1× ([`Hoch2`] und [`Runter2`] mit [`Halbband::stufe1`]) in
/// Samples der **Basisrate** bei der Frequenz `f_basis` (0 … 0,5, bezogen auf die Basisrate).
/// Der Abwärtstaster gibt sein Ergebnis zum Zeitpunkt des zweiten Samples jedes Paars aus;
/// das zählt als ein Sample der hohen Rate weniger.
pub fn laufzeit_rundweg_2x(f_basis: f64) -> f64 {
    (2.0 * gruppenlaufzeit_iir(&Halbband::stufe1(), f_basis / 2.0) - 1.0) / 2.0
}

/// Laufzeit des Rundwegs 1× → 4× → 1× ([`Hoch4`] und [`Runter4`]) in Samples der Basisrate.
/// Bei tiefen Frequenzen etwa 4,3 Samples, bei 20 kHz und 44,1 kHz Abtastrate etwa 19.
pub fn laufzeit_rundweg_4x(f_basis: f64) -> f64 {
    laufzeit_rundweg_2x(f_basis) + (2.0 * gruppenlaufzeit_iir(&Halbband::stufe2(), f_basis / 4.0) - 1.0) / 4.0
}

/// Laufzeit des Rundwegs 1× → 8× → 1× ([`Hoch8`] und [`Runter8`]) in Samples der Basisrate.
pub fn laufzeit_rundweg_8x(f_basis: f64) -> f64 {
    laufzeit_rundweg_4x(f_basis) + (2.0 * gruppenlaufzeit_iir(&Halbband::stufe3(), f_basis / 8.0) - 1.0) / 8.0
}

// ---------------------------------------------------------------------------
// linearphasig
// ---------------------------------------------------------------------------

/// Länge des Filters, das [`halbband_fir`] zu diesen Angaben entwirft (`4 · m + 3`), ohne es zu
/// berechnen. Reserviert nichts.
pub fn halbband_fir_laenge(sperr_db: f64, uebergang: f64) -> usize {
    let a = sperr_db.max(30.0);
    let dw = 2.0 * PI * uebergang.clamp(1.0e-3, 0.49);
    let roh = ((a - 8.0) / (2.285 * dw)).ceil() as usize + 1;
    // auf 4m + 3 aufrunden
    let m = roh.saturating_sub(3).div_ceil(4);
    4 * m + 3
}

/// Halbband-FIR mit Kaiser-Fenster: `sperr_db` Sperrdämpfung, `uebergang` wie bei
/// [`Halbband::neu`]. Die Länge ist `4 · m + 3`; jeder zweite Koeffizient außer dem mittleren
/// ist 0. Liefert die Koeffizienten (Summe 1).
pub fn halbband_fir(sperr_db: f64, uebergang: f64) -> Vec<f64> {
    let a = sperr_db.max(30.0);
    let beta = if a > 50.0 { 0.1102 * (a - 8.7) } else { 0.5842 * (a - 21.0).powf(0.4) + 0.07886 * (a - 21.0) };
    let n = halbband_fir_laenge(sperr_db, uebergang);
    let mitte = (n - 1) as f64 / 2.0;
    let i0 = |x: f64| {
        let (mut s, mut t, mut k) = (1.0, 1.0, 1.0);
        while t > 1.0e-17 * s {
            t *= (x / (2.0 * k)).powi(2);
            s += t;
            k += 1.0;
        }
        s
    };
    let mut h: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 - mitte;
            let ideal = if t == 0.0 { 0.5 } else { (PI * t / 2.0).sin() / (PI * t) };
            let r = t / mitte;
            ideal * i0(beta * (1.0 - r * r).max(0.0).sqrt()) / i0(beta)
        })
        .collect();
    // exakte Halbband-Eigenschaft: gerade Abstände zur Mitte sind 0, die Mitte ist ½
    let c = (n - 1) / 2;
    for (i, v) in h.iter_mut().enumerate() {
        let abstand = i.abs_diff(c);
        if abstand != 0 && abstand % 2 == 0 {
            *v = 0.0;
        }
    }
    h[c] = 0.5;
    let rest: f64 = h.iter().enumerate().filter(|(i, _)| *i != c).map(|(_, v)| *v).sum();
    for (i, v) in h.iter_mut().enumerate() {
        if i != c {
            *v *= 0.5 / rest;
        }
    }
    h
}

/// Gemeinsamer Kern der FIR-Taster: die Koeffizienten ungleich 0 abseits der Mitte (eine
/// Hälfte, symmetrisch) und ein Ring für die Eingangswerte.
#[derive(Clone, Debug)]
struct FirKern {
    /// `h[c ± (2k + 1)]` für k = 0 …
    seite: Box<[f64]>,
    ring: Box<[f64]>,
    pos: usize,
}

impl FirKern {
    fn neu(sperr_db: f64, uebergang: f64) -> FirKern {
        let h = halbband_fir(sperr_db, uebergang);
        let c = (h.len() - 1) / 2;
        let seite: Box<[f64]> = (0..).map(|k| c + 2 * k + 1).take_while(|&i| i < h.len()).map(|i| h[i]).collect();
        let lang = (2 * seite.len()).next_power_of_two();
        FirKern { seite, ring: vec![0.0; lang].into_boxed_slice(), pos: 0 }
    }

    /// Länge des vollen Filters in Samples der hohen Rate
    fn laenge(&self) -> usize {
        4 * self.seite.len() - 1
    }

    #[inline]
    fn schieben(&mut self, x: f64) {
        self.pos = (self.pos + 1) & (self.ring.len() - 1);
        self.ring[self.pos] = x;
    }

    /// Wert `k` Schritte zurück (0 = der jüngste)
    #[inline]
    fn alt(&self, k: usize) -> f64 {
        self.ring[(self.pos + self.ring.len() - k) & (self.ring.len() - 1)]
    }

    /// Faltung mit den ungeraden Koeffizienten über die `2 · seite.len()` jüngsten Werte
    #[inline]
    fn ungerade(&self) -> f64 {
        let m = self.seite.len();
        let mut s = 0.0;
        for (k, &h) in self.seite.iter().enumerate() {
            s += h * (self.alt(m - 1 - k) + self.alt(m + k));
        }
        s
    }

    fn zuruecksetzen(&mut self) {
        self.ring.fill(0.0);
    }
}

/// Aufwärtstaster 1× → 2×, linearphasig. Reserviert beim Anlegen.
#[derive(Clone, Debug)]
pub struct Hoch2Fir {
    k: FirKern,
}

impl Hoch2Fir {
    pub fn neu(sperr_db: f64, uebergang: f64) -> Hoch2Fir {
        Hoch2Fir { k: FirKern::neu(sperr_db, uebergang) }
    }

    /// Verzögerung dieses Filters in Samples der **hohen** Rate: `(N − 1) / 2`.
    pub fn latenz(&self) -> usize {
        (self.k.laenge() - 1) / 2
    }

    #[inline]
    pub fn schritt(&mut self, x: f64) -> [f64; 2] {
        self.k.schieben(x);
        let m = self.k.seite.len();
        // Nullen einfügen und filtern (mal 2): Das erste Sample trifft nur die Koeffizienten
        // abseits der Mitte, das zweite nur den mittleren (½ · 2 = reine Verzögerung)
        [2.0 * self.k.ungerade(), self.k.alt(m - 1)]
    }

    pub fn zuruecksetzen(&mut self) {
        self.k.zuruecksetzen();
    }
}

/// Abwärtstaster 2× → 1×, linearphasig. Reserviert beim Anlegen.
#[derive(Clone, Debug)]
pub struct Runter2Fir {
    k: FirKern,
    /// Verzögerung für den Zweig des mittleren Koeffizienten
    mitte: Box<[f64]>,
    mpos: usize,
}

impl Runter2Fir {
    pub fn neu(sperr_db: f64, uebergang: f64) -> Runter2Fir {
        let k = FirKern::neu(sperr_db, uebergang);
        let lang = (k.seite.len() + 1).next_power_of_two();
        Runter2Fir { k, mitte: vec![0.0; lang].into_boxed_slice(), mpos: 0 }
    }

    /// Verzögerung dieses Filters in Samples der **hohen** Rate: `(N − 1) / 2`.
    pub fn latenz(&self) -> usize {
        (self.k.laenge() - 1) / 2
    }

    #[inline]
    pub fn schritt(&mut self, x: [f64; 2]) -> f64 {
        // Polyphasen: das erste Sample jedes Paars trifft die Koeffizienten abseits der Mitte,
        // das zweite (um die halbe Filterlänge verzögert) den mittleren. So ist die Verzögerung
        // des Rundwegs mit `Hoch2Fir` eine ganze Zahl von Samples der niedrigen Rate.
        self.k.schieben(x[0]);
        self.mpos = (self.mpos + 1) & (self.mitte.len() - 1);
        self.mitte[self.mpos] = x[1];
        let m = self.k.seite.len();
        let mitte = self.mitte[(self.mpos + self.mitte.len() - m) & (self.mitte.len() - 1)];
        0.5 * mitte + self.k.ungerade()
    }

    pub fn zuruecksetzen(&mut self) {
        self.k.zuruecksetzen();
        self.mitte.fill(0.0);
    }
}

// ---------------------------------------------------------------------------
// linearphasige Kaskade 2× … 32×
// ---------------------------------------------------------------------------

/// Höchste Zahl von Halbband-Stufen der Kaskade (2⁵ = 32×).
pub const KASKADE_STUFEN: usize = 5;
/// Höchster Faktor der Kaskade.
pub const KASKADE_FAKTOR: usize = 1 << KASKADE_STUFEN;
/// Sperrdämpfung jeder Stufe der Kaskade in dB (Entwurfswert des Kaiser-Fensters; gemessen
/// im Test `kaskade_sperrt_und_laesst_durch`).
pub const KASKADE_SPERR_DB: f64 = 110.0;

/// Übergangsbreite der Stufe `stufe` (1 = 1× ↔ 2×, 2 = 2× ↔ 4× …) bezogen auf ihre hohe Rate.
/// Das Durchlassband reicht bis 20 kHz (bei Abtastraten unter 44,1 kHz bis 0,4535 · fs), das
/// Sperrband beginnt beim Spiegel davon. Höhere Stufen dürfen deshalb immer breiter und kürzer
/// werden.
pub fn kaskade_uebergang(stufe: usize, abtastrate: f64) -> f64 {
    let durchlass = 20_000.0f64.min(0.4535 * abtastrate);
    (0.5 - 2.0 * durchlass / ((1u64 << stufe) as f64 * abtastrate)).clamp(0.02, 0.49)
}

/// Laufzeit des Rundwegs hoch und wieder herunter über die ersten `stufen` Stufen, in Samples
/// der **obersten** Rate (2^stufen · fs). Ohne Speicherreservierung.
pub fn kaskade_laufzeit_oben(stufen: usize, abtastrate: f64) -> usize {
    (1..=stufen.min(KASKADE_STUFEN)).map(|i| (halbband_fir_laenge(KASKADE_SPERR_DB, kaskade_uebergang(i, abtastrate)) - 1) << (stufen - i)).sum()
}

/// Laufzeit nur des Aufwärtswegs über `stufen` Stufen in Samples der obersten Rate (die Hälfte
/// des Rundwegs).
pub fn kaskade_laufzeit_hoch(stufen: usize, abtastrate: f64) -> usize {
    kaskade_laufzeit_oben(stufen, abtastrate) / 2
}

/// So viele Samples der obersten Rate fehlen dem Rundweg über `stufen` Stufen bis zur nächsten
/// ganzen Zahl von Samples der Basisrate. Wer diese Verzögerung bei der hohen Rate zufügt,
/// bekommt einen Rundweg mit ganzzahliger Latenz.
pub fn kaskade_auffuellen(stufen: usize, abtastrate: f64) -> usize {
    let n = 1usize << stufen;
    (n - kaskade_laufzeit_oben(stufen, abtastrate) % n) % n
}

/// Latenz des aufgefüllten Rundwegs über `stufen` Stufen in Samples der Basisrate.
pub fn kaskade_latenz(stufen: usize, abtastrate: f64) -> usize {
    (kaskade_laufzeit_oben(stufen, abtastrate) + kaskade_auffuellen(stufen, abtastrate)) >> stufen
}

/// Linearphasiger Aufwärtstaster 1× → 2^k (k = 1 … 5) aus Halbband-FIR-Stufen. Alle fünf
/// Stufen werden beim Anlegen reserviert; `schritt` nutzt die ersten `stufen` davon, der Faktor
/// lässt sich also im Betrieb wechseln ([`KaskadeHoch::zuruecksetzen`] danach aufrufen).
#[derive(Clone, Debug)]
pub struct KaskadeHoch {
    stufen: [Hoch2Fir; KASKADE_STUFEN],
}

impl KaskadeHoch {
    pub fn neu(abtastrate: f64) -> KaskadeHoch {
        KaskadeHoch { stufen: std::array::from_fn(|i| Hoch2Fir::neu(KASKADE_SPERR_DB, kaskade_uebergang(i + 1, abtastrate))) }
    }

    /// Ein Sample der Basisrate → `2^stufen` Samples in `aus[..2^stufen]` (zeitlich geordnet).
    #[inline]
    pub fn schritt(&mut self, x: f64, stufen: usize, aus: &mut [f64; KASKADE_FAKTOR]) {
        let k = stufen.min(KASKADE_STUFEN);
        aus[0] = x;
        let mut anzahl = 1;
        for stufe in self.stufen.iter_mut().take(k) {
            // von hinten nach vorn schreiben geht nicht (Reihenfolge der Filterzustände), also
            // erst rechnen, dann spreizen
            let mut tmp = [0.0f64; KASKADE_FAKTOR];
            for i in 0..anzahl {
                let [a, b] = stufe.schritt(aus[i]);
                tmp[2 * i] = a;
                tmp[2 * i + 1] = b;
            }
            anzahl *= 2;
            aus[..anzahl].copy_from_slice(&tmp[..anzahl]);
        }
    }

    pub fn zuruecksetzen(&mut self) {
        for s in self.stufen.iter_mut() {
            s.zuruecksetzen();
        }
    }
}

/// Linearphasiger Abwärtstaster 2^k → 1×, Gegenstück zu [`KaskadeHoch`].
#[derive(Clone, Debug)]
pub struct KaskadeRunter {
    stufen: [Runter2Fir; KASKADE_STUFEN],
}

impl KaskadeRunter {
    pub fn neu(abtastrate: f64) -> KaskadeRunter {
        KaskadeRunter { stufen: std::array::from_fn(|i| Runter2Fir::neu(KASKADE_SPERR_DB, kaskade_uebergang(i + 1, abtastrate))) }
    }

    /// `2^stufen` Samples der hohen Rate (zeitlich geordnet) → ein Sample der Basisrate.
    #[inline]
    pub fn schritt(&mut self, ein: &[f64; KASKADE_FAKTOR], stufen: usize) -> f64 {
        let k = stufen.min(KASKADE_STUFEN);
        let mut buf = *ein;
        let mut anzahl = 1usize << k;
        for stufe in self.stufen[..k].iter_mut().rev() {
            anzahl /= 2;
            for i in 0..anzahl {
                buf[i] = stufe.schritt([buf[2 * i], buf[2 * i + 1]]);
            }
        }
        buf[0]
    }

    pub fn zuruecksetzen(&mut self) {
        for s in self.stufen.iter_mut() {
            s.zuruecksetzen();
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    /// Amplitude und Phase des Anteils bei `f` (bezogen auf die Abtastrate von `x`)
    fn anteil(x: &[f64], f: f64) -> (f64, f64) {
        let (mut re, mut im) = (0.0, 0.0);
        for (n, v) in x.iter().enumerate() {
            let w = 2.0 * PI * f * n as f64;
            re += v * w.cos();
            im -= v * w.sin();
        }
        let n = x.len() as f64;
        ((re * re + im * im).sqrt() * 2.0 / n, im.atan2(re))
    }

    #[test]
    fn sperrdaempfung_und_durchlass() {
        // Stufe 1: bezogen auf 2 × 44,1 kHz liegt 20 kHz bei 0,2268
        let h = Halbband::stufe1();
        let mut schlecht: f64 = 0.0;
        let mut f = 0.0;
        while f <= 0.2268 {
            schlecht = schlecht.max(h.betrag_db(f).abs());
            f += 0.0005;
        }
        assert!(schlecht < 1.0e-4, "Welligkeit im Durchlass {schlecht} dB");
        let mut sperr: f64 = -400.0;
        let mut f = 0.5 - 0.2268;
        while f <= 0.5 {
            sperr = sperr.max(h.betrag_db(f));
            f += 0.0005;
        }
        assert!(sperr < -100.0, "Sperrdämpfung Stufe 1: {sperr} dB");
        // Stufe 2: Nutzband bis 0,125 (halbe Basisrate), Sperrband ab 0,375
        let h = Halbband::stufe2();
        let mut schlecht: f64 = 0.0;
        let mut sperr: f64 = -400.0;
        let mut f = 0.0;
        while f <= 0.125 {
            schlecht = schlecht.max(h.betrag_db(f).abs());
            sperr = sperr.max(h.betrag_db(0.5 - f));
            f += 0.0005;
        }
        assert!(schlecht < 1.0e-4, "Welligkeit Stufe 2: {schlecht} dB");
        assert!(sperr < -100.0, "Sperrdämpfung Stufe 2: {sperr} dB");
        // Koeffizienten liegen streng zwischen 0 und 1 und steigen
        for h in [Halbband::stufe1(), Halbband::stufe2()] {
            let k = h.koeffizienten();
            assert!(k.windows(2).all(|w| w[0] < w[1]) && k[0] > 0.0 && k[k.len() - 1] < 1.0, "{k:?}");
        }
    }

    #[test]
    fn hoch_und_runter_2x_entsprechen_der_antwort() {
        let h = Halbband::stufe1();
        // Aufwärts: Sinus bei 0,05 der hohen Rate bleibt, sein Spiegel bei 0,45 ist weg
        let mut hoch = Hoch2::neu(h);
        let n = 8192;
        let mut aus = Vec::with_capacity(2 * n);
        for i in 0..n {
            let x = (2.0 * PI * 0.1 * i as f64).sin();
            aus.extend(hoch.schritt(x));
        }
        let teil = &aus[4096..4096 + 8000];
        let (a, _) = anteil(teil, 0.05);
        let (spiegel, _) = anteil(teil, 0.45);
        assert!((a - 1.0).abs() < 1.0e-6, "Durchlass aufwärts {a}");
        assert!(spiegel < 1.0e-5, "Spiegel aufwärts {spiegel}");
        // Abwärts: ein Ton im Sperrband (0,4 der hohen Rate) faltet nicht hörbar ins Nutzband
        let mut runter = Runter2::neu(h);
        let mut aus = Vec::with_capacity(n);
        for i in 0..n {
            let a = (2.0 * PI * 0.4 * (2 * i) as f64).sin();
            let b = (2.0 * PI * 0.4 * (2 * i + 1) as f64).sin();
            aus.push(runter.schritt([a, b]));
        }
        // 0,4 der hohen Rate = 0,8 der niedrigen → Alias bei 0,2
        let (alias, _) = anteil(&aus[2048..2048 + 6000], 0.2);
        assert!(alias < 1.0e-5, "Alias abwärts {alias}");
        // und ein Ton im Durchlass kommt mit Amplitude 1 an
        let mut runter = Runter2::neu(h);
        let mut aus = Vec::with_capacity(n);
        for i in 0..n {
            let a = (2.0 * PI * 0.05 * (2 * i) as f64).sin();
            let b = (2.0 * PI * 0.05 * (2 * i + 1) as f64).sin();
            aus.push(runter.schritt([a, b]));
        }
        let (a, _) = anteil(&aus[2048..2048 + 6000], 0.1);
        assert!((a - 1.0).abs() < 1.0e-6, "Durchlass abwärts {a}");
    }

    #[test]
    fn rundweg_4x_ist_im_nutzband_ein_allpass() {
        // 1× → 4× → 1× ohne Nichtlinearität: Betrag 1 bis 20 kHz bei 44,1 kHz (0,4535)
        for f in [0.001, 0.01, 0.1, 0.25, 0.4, 0.4535] {
            let mut hoch = Hoch4::neu();
            let mut runter = Runter4::neu();
            let n = 16_384;
            let aus: Vec<f64> = (0..n).map(|i| runter.schritt(hoch.schritt((2.0 * PI * f * i as f64).sin()))).collect();
            // kohärentes Fenster: ganze Perioden
            let perioden = (8000.0 * f).floor().max(1.0);
            let lang = (perioden / f).round() as usize;
            let (a, _) = anteil(&aus[n - lang..], f);
            assert!((20.0 * a.log10()).abs() < 0.01, "Rundweg bei {f}: {} dB", 20.0 * a.log10());
        }
    }

    #[test]
    fn rundweg_8x_ist_im_nutzband_ein_allpass_mit_bekannter_laufzeit() {
        let h = Halbband::stufe3();
        assert!(h.betrag_db(0.4375) < -100.0 && h.betrag_db(0.0625).abs() < 1.0e-4);
        for f in [0.001, 0.1, 0.4535] {
            let (mut hoch, mut runter) = (Hoch8::neu(), Runter8::neu());
            let n = 16_384;
            let aus: Vec<f64> = (0..n).map(|i| runter.schritt(hoch.schritt((2.0 * PI * f * i as f64).sin()))).collect();
            let lang = ((8000.0 * f).floor().max(1.0) / f).round() as usize;
            let (a, _) = anteil(&aus[n - lang..], f);
            assert!((20.0 * a.log10()).abs() < 0.01, "Rundweg 8× bei {f}: {} dB", 20.0 * a.log10());
        }
        let (mut hoch, mut runter) = (Hoch8::neu(), Runter8::neu());
        let antwort: Vec<f64> = (0..4096).map(|i| runter.schritt(hoch.schritt(if i == 0 { 1.0 } else { 0.0 }))).collect();
        let summe: f64 = antwort.iter().sum();
        let schwerpunkt: f64 = antwort.iter().enumerate().map(|(i, v)| i as f64 * v).sum::<f64>() / summe;
        assert!((schwerpunkt - laufzeit_rundweg_8x(1.0e-4)).abs() < 0.05, "Schwerpunkt {schwerpunkt} gegen {}", laufzeit_rundweg_8x(1.0e-4));
        assert!(schwerpunkt > 4.0 && schwerpunkt < 5.5, "Laufzeit 8× bei tiefen Frequenzen {schwerpunkt}");
    }

    #[test]
    fn laufzeit_iir_ist_klein_und_steigt_zur_bandkante() {
        let rundweg = laufzeit_rundweg_4x;
        let tief = rundweg(0.002);
        let mitte = rundweg(0.1);
        let hoch = rundweg(0.4535);
        assert!(tief > 1.0 && tief < 6.0, "Laufzeit bei tiefen Frequenzen {tief}");
        assert!(mitte >= tief && hoch > mitte, "{tief} {mitte} {hoch}");
        assert!(hoch < 25.0, "Laufzeit an der Bandkante {hoch}");
        assert!((tief - 4.27).abs() < 0.05, "Laufzeit bei tiefen Frequenzen {tief}");
        // Gegenprobe im Zeitbereich: Schwerpunkt der Impulsantwort des Rundwegs
        let mut hoch4 = Hoch4::neu();
        let mut runter4 = Runter4::neu();
        let antwort: Vec<f64> = (0..4096).map(|i| runter4.schritt(hoch4.schritt(if i == 0 { 1.0 } else { 0.0 }))).collect();
        let summe: f64 = antwort.iter().sum();
        let schwerpunkt: f64 = antwort.iter().enumerate().map(|(i, v)| i as f64 * v).sum::<f64>() / summe;
        assert!((summe - 1.0).abs() < 1.0e-9, "Gleichanteil {summe}");
        assert!((schwerpunkt - rundweg(1.0e-4)).abs() < 0.05, "Schwerpunkt {schwerpunkt} gegen {}", rundweg(1.0e-4));
    }

    #[test]
    fn fir_halbband_ist_linearphasig_mit_fester_latenz() {
        let h = halbband_fir(100.0, 0.046);
        let n = h.len();
        assert_eq!(n % 4, 3);
        assert!(h.iter().zip(h.iter().rev()).all(|(a, b)| (a - b).abs() < 1.0e-15), "symmetrisch");
        assert!((h.iter().sum::<f64>() - 1.0).abs() < 1.0e-12);
        // Betrag: Durchlass und Sperrband
        let betrag = |f: f64| {
            let (mut re, mut im) = (0.0, 0.0);
            for (i, v) in h.iter().enumerate() {
                re += v * (2.0 * PI * f * i as f64).cos();
                im -= v * (2.0 * PI * f * i as f64).sin();
            }
            20.0 * (re * re + im * im).sqrt().max(1.0e-20).log10()
        };
        assert!(betrag(0.2268).abs() < 0.001, "Durchlass {}", betrag(0.2268));
        assert!(betrag(0.2732) < -95.0 && betrag(0.4) < -95.0, "Sperrband {} {}", betrag(0.2732), betrag(0.4));
        // Rundweg: Impuls kommt nach genau (N − 1) / 2 Samples der Basisrate, Rest symmetrisch
        let mut hoch = Hoch2Fir::neu(100.0, 0.046);
        let mut runter = Runter2Fir::neu(100.0, 0.046);
        assert_eq!(hoch.latenz(), (n - 1) / 2);
        let latenz = (hoch.latenz() + runter.latenz()) / 2;
        let antwort: Vec<f64> = (0..2 * n).map(|i| runter.schritt(hoch.schritt(if i == 0 { 1.0 } else { 0.0 }))).collect();
        let (wo, spitze) = antwort.iter().enumerate().fold((0, 0.0f64), |(wi, wv), (i, v)| if v.abs() > wv { (i, v.abs()) } else { (wi, wv) });
        assert_eq!(wo, latenz, "Spitze der Impulsantwort");
        assert!(spitze > 0.9 && spitze < 1.01, "Spitze {spitze}");
        for k in 1..latenz {
            assert!((antwort[latenz - k] - antwort[latenz + k]).abs() < 1.0e-12, "symmetrisch um die Latenz");
        }
        // Sinus im Durchlass kommt mit Amplitude 1 und reiner Verzögerung an
        let mut hoch = Hoch2Fir::neu(100.0, 0.046);
        let mut runter = Runter2Fir::neu(100.0, 0.046);
        let f = 0.31;
        let aus: Vec<f64> = (0..4096).map(|i| runter.schritt(hoch.schritt((2.0 * PI * f * i as f64).sin()))).collect();
        for i in 2000..2100 {
            let soll = (2.0 * PI * f * (i - latenz) as f64).sin();
            assert!((aus[i] - soll).abs() < 1.0e-4, "Sample {i}: {} statt {soll}", aus[i]);
        }
    }
    #[test]
    fn laenge_ohne_entwurf_stimmt() {
        for (a, u) in [(100.0, 0.046), (110.0, 0.0833), (110.0, 0.2917), (110.0, 0.474), (60.0, 0.2)] {
            assert_eq!(halbband_fir_laenge(a, u), halbband_fir(a, u).len(), "{a} dB, {u}");
        }
    }

    #[test]
    fn kaskade_hat_ganzzahlige_latenz_und_verstaerkung_eins() {
        for fs in [44_100.0, 48_000.0, 96_000.0] {
            for stufen in 1..=KASKADE_STUFEN {
                let n = 1usize << stufen;
                let auffuellen = kaskade_auffuellen(stufen, fs);
                let latenz = kaskade_latenz(stufen, fs);
                assert_eq!((kaskade_laufzeit_oben(stufen, fs) + auffuellen) % n, 0);
                let (mut hoch, mut runter) = (KaskadeHoch::neu(fs), KaskadeRunter::neu(fs));
                // Verzögerung bei der hohen Rate
                let mut ring = vec![0.0f64; auffuellen.max(1)];
                let mut pos = 0;
                let lang = 4 * latenz + 64;
                let mut antwort = Vec::with_capacity(lang);
                for i in 0..lang {
                    let mut oben = [0.0; KASKADE_FAKTOR];
                    hoch.schritt(if i == 0 { 1.0 } else { 0.0 }, stufen, &mut oben);
                    if auffuellen > 0 {
                        for v in oben[..n].iter_mut() {
                            std::mem::swap(v, &mut ring[pos]);
                            pos = (pos + 1) % auffuellen;
                        }
                    }
                    antwort.push(runter.schritt(&oben, stufen));
                }
                let (wo, spitze) = antwort.iter().enumerate().fold((0, 0.0f64), |(wi, wv), (i, v)| if v.abs() > wv { (i, v.abs()) } else { (wi, wv) });
                assert_eq!(wo, latenz, "{fs} Hz, {n}×: Spitze der Impulsantwort");
                assert!(spitze > 0.9 && spitze < 1.01, "{fs} Hz, {n}×: Spitze {spitze}");
                for k in 1..latenz.min(40) {
                    assert!((antwort[latenz - k] - antwort[latenz + k]).abs() < 1.0e-9, "{fs} Hz, {n}×: symmetrisch um die Latenz");
                }
                assert!((antwort.iter().sum::<f64>() - 1.0).abs() < 1.0e-6, "{fs} Hz, {n}×: Gleichanteil");
            }
        }
        // die Latenz aller Faktoren liegt eng beisammen (die erste Stufe bestimmt sie)
        let l: Vec<usize> = (1..=KASKADE_STUFEN).map(|s| kaskade_latenz(s, 48_000.0)).collect();
        assert!(l.windows(2).all(|w| w[0] <= w[1]) && l[4] - l[0] <= 12, "{l:?}");
    }

    #[test]
    fn kaskade_sperrt_und_laesst_durch() {
        let fs = 48_000.0;
        for stufen in [1usize, 3, 5] {
            let n = 1usize << stufen;
            // Durchlass: 1 kHz und 20 kHz kommen mit Amplitude 1 zurück
            for hz in [1000.0, 20_000.0] {
                let (mut hoch, mut runter) = (KaskadeHoch::neu(fs), KaskadeRunter::neu(fs));
                let aus: Vec<f64> = (0..8192)
                    .map(|i| {
                        let mut oben = [0.0; KASKADE_FAKTOR];
                        hoch.schritt((2.0 * PI * hz / fs * i as f64).sin(), stufen, &mut oben);
                        runter.schritt(&oben, stufen)
                    })
                    .collect();
                let f = hz / fs;
                let lang = ((4000.0 * f).floor().max(1.0) / f).round() as usize;
                let (a, _) = anteil(&aus[8192 - lang..], f);
                assert!((20.0 * a.log10()).abs() < 0.01, "{n}×, {hz} Hz: {} dB", 20.0 * a.log10());
            }
            // Sperren: ein Ton bei 30 kHz, erst bei der hohen Rate erzeugt (wie ein Oberton einer
            // Kennlinie), darf nach dem Heruntertasten nicht als Alias bei 18 kHz erscheinen
            let mut runter = KaskadeRunter::neu(fs);
            let oben_rate = fs * n as f64;
            let aus: Vec<f64> = (0..8192)
                .map(|i| {
                    let mut oben = [0.0; KASKADE_FAKTOR];
                    for (j, v) in oben[..n].iter_mut().enumerate() {
                        *v = (2.0 * PI * 30_000.0 / oben_rate * (i * n + j) as f64).sin();
                    }
                    runter.schritt(&oben, stufen)
                })
                .collect();
            let (alias, _) = anteil(&aus[2192..2192 + 6000], 18_000.0 / fs);
            assert!(20.0 * alias.max(1e-12).log10() < -100.0, "{n}×: Alias {} dB", 20.0 * alias.max(1e-12).log10());
        }
    }
}
