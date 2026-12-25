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

    #[inline]
    fn still(&self) -> bool {
        self.x.iter().chain(self.y.iter()).all(|v| v.abs() < 1.0e-18)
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

    #[inline]
    pub fn still(&self) -> bool {
        self.z.still()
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

    #[inline]
    pub fn still(&self) -> bool {
        self.z.still()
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
/// Hälfte, symmetrisch) und ein gespiegelter Ringpuffer (`2 · cap`) für zusammenhängendes
/// Lesen ohne Bitmasken und mit SIMD-Faltung (AVX/SSE2).
#[derive(Clone, Debug)]
struct FirKern {
    /// `h[c ± (2k + 1)]` für k = 0 … m − 1
    seite: Box<[f64]>,
    /// Gespiegelter Ringpuffer der Länge `2 · cap` (`cap = 2 · m`): jedes Sample steht an `pos`
    /// und `pos + cap`, sodass vor- und rückwärts zusammenhängende Slices gelesen werden können.
    ring: Box<[f64]>,
    cap: usize,
    pos: usize,
    avx: bool,
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx")]
unsafe fn fir_ungerade_mono_avx(seite: &[f64], fwd: &[f64], bwd: &[f64]) -> f64 {
    use std::arch::x86_64::*;
    let m = seite.len();
    let hp = seite.as_ptr();
    let fp = fwd.as_ptr();
    let bp = bwd.as_ptr();
    let mut a0 = _mm256_setzero_pd();
    let mut a1 = _mm256_setzero_pd();
    let mut k = 0usize;
    while k + 8 <= m {
        unsafe {
            let vf0 = _mm256_loadu_pd(fp.add(k));
            let vb0 = _mm256_loadu_pd(bp.add(m - k - 4));
            let vb0 = _mm256_permute_pd(_mm256_permute2f128_pd(vb0, vb0, 0x01), 0b0101);
            let vh0 = _mm256_loadu_pd(hp.add(k));
            a0 = _mm256_add_pd(a0, _mm256_mul_pd(vh0, _mm256_add_pd(vf0, vb0)));

            let vf1 = _mm256_loadu_pd(fp.add(k + 4));
            let vb1 = _mm256_loadu_pd(bp.add(m - k - 8));
            let vb1 = _mm256_permute_pd(_mm256_permute2f128_pd(vb1, vb1, 0x01), 0b0101);
            let vh1 = _mm256_loadu_pd(hp.add(k + 4));
            a1 = _mm256_add_pd(a1, _mm256_mul_pd(vh1, _mm256_add_pd(vf1, vb1)));
        }
        k += 8;
    }
    if k + 4 <= m {
        unsafe {
            let vf0 = _mm256_loadu_pd(fp.add(k));
            let vb0 = _mm256_loadu_pd(bp.add(m - k - 4));
            let vb0 = _mm256_permute_pd(_mm256_permute2f128_pd(vb0, vb0, 0x01), 0b0101);
            let vh0 = _mm256_loadu_pd(hp.add(k));
            a0 = _mm256_add_pd(a0, _mm256_mul_pd(vh0, _mm256_add_pd(vf0, vb0)));
        }
        k += 4;
    }
    let sum256 = _mm256_add_pd(a0, a1);
    let sum128 = _mm_add_pd(_mm256_castpd256_pd128(sum256), _mm256_extractf128_pd(sum256, 1));
    let mut s = _mm_cvtsd_f64(_mm_add_sd(sum128, _mm_unpackhi_pd(sum128, sum128)));
    while k < m {
        unsafe {
            s += *hp.add(k) * (*fp.add(k) + *bp.add(m - 1 - k));
        }
        k += 1;
    }
    s
}

#[inline]
fn fir_ungerade_mono_skalar(seite: &[f64], fwd: &[f64], bwd: &[f64]) -> f64 {
    let m = seite.len();
    let (mut s0, mut s1, mut s2, mut s3) = (0.0, 0.0, 0.0, 0.0);
    let mut k = 0usize;
    while k + 4 <= m {
        let j = m - 1 - k;
        s0 += seite[k] * (fwd[k] + bwd[j]);
        s1 += seite[k + 1] * (fwd[k + 1] + bwd[j - 1]);
        s2 += seite[k + 2] * (fwd[k + 2] + bwd[j - 2]);
        s3 += seite[k + 3] * (fwd[k + 3] + bwd[j - 3]);
        k += 4;
    }
    let mut s = (s0 + s1) + (s2 + s3);
    while k < m {
        s += seite[k] * (fwd[k] + bwd[m - 1 - k]);
        k += 1;
    }
    s
}

impl FirKern {
    fn neu(sperr_db: f64, uebergang: f64) -> FirKern {
        let h = halbband_fir(sperr_db, uebergang);
        let c = (h.len() - 1) / 2;
        let seite: Box<[f64]> = (0..).map(|k| c + 2 * k + 1).take_while(|&i| i < h.len()).map(|i| h[i]).collect();
        let cap = (2 * seite.len()).max(2);
        #[cfg(target_arch = "x86_64")]
        let avx = std::is_x86_feature_detected!("avx");
        #[cfg(not(target_arch = "x86_64"))]
        let avx = false;
        FirKern { seite, ring: vec![0.0; 2 * cap].into_boxed_slice(), cap, pos: 0, avx }
    }

    /// Länge des vollen Filters in Samples der hohen Rate
    fn laenge(&self) -> usize {
        4 * self.seite.len() - 1
    }

    #[inline(always)]
    fn schieben(&mut self, x: f64) {
        self.pos += 1;
        if self.pos == self.cap {
            self.pos = 0;
        }
        self.ring[self.pos] = x;
        self.ring[self.pos + self.cap] = x;
    }

    /// Wert `k` Schritte zurück (0 = der jüngste, `k < cap`)
    #[inline(always)]
    fn alt(&self, k: usize) -> f64 {
        self.ring[self.pos + self.cap - k]
    }

    /// Faltung mit den ungeraden Koeffizienten über die `2 · seite.len()` jüngsten Werte
    #[inline(always)]
    fn ungerade(&self) -> f64 {
        let m = self.seite.len();
        let p = self.pos + self.cap;
        let fwd = &self.ring[p - m + 1..p + 1];
        let bwd = &self.ring[p - 2 * m + 1..p - m + 1];
        #[cfg(target_arch = "x86_64")]
        if self.avx {
            // SAFETY: `self.avx` ist nur wahr, wenn `is_x86_feature_detected!("avx")` beim Anlegen wahr war.
            return unsafe { fir_ungerade_mono_avx(&self.seite, fwd, bwd) };
        }
        fir_ungerade_mono_skalar(&self.seite, fwd, bwd)
    }

    fn zuruecksetzen(&mut self) {
        self.ring.fill(0.0);
        self.pos = 0;
    }
}

/// Stereo-gepaarter FIR-Kern (`[L, R]` nebeneinander im gespiegelten Ringpuffer): beide Kanäle
/// teilen sich dieselben Koeffizienten `h[k]` im Cache und rechnen parallel in SSE2/AVX2+FMA.
#[derive(Clone, Debug)]
struct FirKernStereo {
    /// Koeffizienten je Tap verdoppelt `[h0, h0, h1, h1, ...]` für direkte 128-/256-Bit-Loads
    seite_2x: Box<[f64]>,
    m: usize,
    ring: Box<[[f64; 2]]>,
    cap: usize,
    pos: usize,
    avx2_fma: bool,
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn fir_ungerade_stereo_fma(seite_2x: *const f64, m: usize, fp: *const f64, bp: *const f64) -> [f64; 2] {
    use std::arch::x86_64::*;
    unsafe {
        // Reines 128-Bit-FMA (exakt 16-Byte-[L,R]-Loads): keine Store-to-Load-Forwarding-Stalls,
        // keine 256-Bit-Permutes (`vperm2f128`) und kein `vzeroupper` zwischen Stufen!
        if m <= 4 {
            let s = match m {
                2 => {
                    let s0 = _mm_mul_pd(_mm_loadu_pd(seite_2x), _mm_add_pd(_mm_loadu_pd(fp), _mm_loadu_pd(bp.add(2))));
                    _mm_fmadd_pd(_mm_loadu_pd(seite_2x.add(2)), _mm_add_pd(_mm_loadu_pd(fp.add(2)), _mm_loadu_pd(bp)), s0)
                }
                3 => {
                    let s0 = _mm_mul_pd(_mm_loadu_pd(seite_2x), _mm_add_pd(_mm_loadu_pd(fp), _mm_loadu_pd(bp.add(4))));
                    let s1 = _mm_mul_pd(_mm_loadu_pd(seite_2x.add(2)), _mm_add_pd(_mm_loadu_pd(fp.add(2)), _mm_loadu_pd(bp.add(2))));
                    _mm_add_pd(_mm_fmadd_pd(_mm_loadu_pd(seite_2x.add(4)), _mm_add_pd(_mm_loadu_pd(fp.add(4)), _mm_loadu_pd(bp)), s0), s1)
                }
                4 => {
                    let s0 = _mm_mul_pd(_mm_loadu_pd(seite_2x), _mm_add_pd(_mm_loadu_pd(fp), _mm_loadu_pd(bp.add(6))));
                    let s1 = _mm_mul_pd(_mm_loadu_pd(seite_2x.add(2)), _mm_add_pd(_mm_loadu_pd(fp.add(2)), _mm_loadu_pd(bp.add(4))));
                    let s0 = _mm_fmadd_pd(_mm_loadu_pd(seite_2x.add(4)), _mm_add_pd(_mm_loadu_pd(fp.add(4)), _mm_loadu_pd(bp.add(2))), s0);
                    let s1 = _mm_fmadd_pd(_mm_loadu_pd(seite_2x.add(6)), _mm_add_pd(_mm_loadu_pd(fp.add(6)), _mm_loadu_pd(bp)), s1);
                    _mm_add_pd(s0, s1)
                }
                _ => _mm_mul_pd(_mm_loadu_pd(seite_2x), _mm_add_pd(_mm_loadu_pd(fp), _mm_loadu_pd(bp))),
            };
            let mut aus = [0.0f64; 2];
            _mm_storeu_pd(aus.as_mut_ptr(), s);
            return aus;
        }
        let mut a0 = _mm_setzero_pd();
        let mut a1 = _mm_setzero_pd();
        let mut a2 = _mm_setzero_pd();
        let mut a3 = _mm_setzero_pd();
        let mut k = 0usize;
        while k + 4 <= m {
            let j = m - 1 - k;
            a0 = _mm_fmadd_pd(_mm_loadu_pd(seite_2x.add(2 * k)), _mm_add_pd(_mm_loadu_pd(fp.add(2 * k)), _mm_loadu_pd(bp.add(2 * j))), a0);
            a1 = _mm_fmadd_pd(_mm_loadu_pd(seite_2x.add(2 * (k + 1))), _mm_add_pd(_mm_loadu_pd(fp.add(2 * (k + 1))), _mm_loadu_pd(bp.add(2 * (j - 1)))), a1);
            a2 = _mm_fmadd_pd(_mm_loadu_pd(seite_2x.add(2 * (k + 2))), _mm_add_pd(_mm_loadu_pd(fp.add(2 * (k + 2))), _mm_loadu_pd(bp.add(2 * (j - 2)))), a2);
            a3 = _mm_fmadd_pd(_mm_loadu_pd(seite_2x.add(2 * (k + 3))), _mm_add_pd(_mm_loadu_pd(fp.add(2 * (k + 3))), _mm_loadu_pd(bp.add(2 * (j - 3)))), a3);
            k += 4;
        }
        let mut s = _mm_add_pd(_mm_add_pd(a0, a1), _mm_add_pd(a2, a3));
        while k < m {
            let j = m - 1 - k;
            s = _mm_fmadd_pd(_mm_loadu_pd(seite_2x.add(2 * k)), _mm_add_pd(_mm_loadu_pd(fp.add(2 * k)), _mm_loadu_pd(bp.add(2 * j))), s);
            k += 1;
        }
        let mut aus = [0.0f64; 2];
        _mm_storeu_pd(aus.as_mut_ptr(), s);
        aus
    }
}

#[inline]
fn fir_ungerade_stereo_skalar(seite_2x: &[f64], m: usize, fwd: &[[f64; 2]], bwd: &[[f64; 2]]) -> [f64; 2] {
    let (mut s0, mut s1) = ([0.0f64; 2], [0.0f64; 2]);
    let mut k = 0usize;
    while k + 2 <= m {
        let j = m - 1 - k;
        let h0 = seite_2x[2 * k];
        let h1 = seite_2x[2 * k + 2];
        s0[0] += h0 * (fwd[k][0] + bwd[j][0]);
        s0[1] += h0 * (fwd[k][1] + bwd[j][1]);
        s1[0] += h1 * (fwd[k + 1][0] + bwd[j - 1][0]);
        s1[1] += h1 * (fwd[k + 1][1] + bwd[j - 1][1]);
        k += 2;
    }
    let mut s = [s0[0] + s1[0], s0[1] + s1[1]];
    if k < m {
        let h = seite_2x[2 * k];
        s[0] += h * (fwd[k][0] + bwd[m - 1 - k][0]);
        s[1] += h * (fwd[k][1] + bwd[m - 1 - k][1]);
    }
    s
}

impl FirKernStereo {
    fn neu(sperr_db: f64, uebergang: f64) -> FirKernStereo {
        let h = halbband_fir(sperr_db, uebergang);
        let c = (h.len() - 1) / 2;
        let mut seite_2x = Vec::new();
        let mut m = 0;
        let mut k = 0;
        while c + 2 * k + 1 < h.len() {
            let v = h[c + 2 * k + 1];
            seite_2x.push(v);
            seite_2x.push(v);
            m += 1;
            k += 1;
        }
        let cap = (2 * m).max(2);
        #[cfg(target_arch = "x86_64")]
        let avx2_fma = std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma");
        #[cfg(not(target_arch = "x86_64"))]
        let avx2_fma = false;
        FirKernStereo { seite_2x: seite_2x.into_boxed_slice(), m, ring: vec![[0.0; 2]; 2 * cap].into_boxed_slice(), cap, pos: 0, avx2_fma }
    }

    fn laenge(&self) -> usize {
        4 * self.m - 1
    }

    #[inline(always)]
    fn schieben(&mut self, x: [f64; 2]) {
        self.pos += 1;
        if self.pos == self.cap {
            self.pos = 0;
        }
        self.ring[self.pos] = x;
        self.ring[self.pos + self.cap] = x;
    }

    #[inline(always)]
    fn alt(&self, k: usize) -> [f64; 2] {
        self.ring[self.pos + self.cap - k]
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,fma")]
    #[inline]
    unsafe fn ungerade_fma(&self) -> [f64; 2] {
        let m = self.m;
        let p = self.pos + self.cap;
        unsafe {
            let rp = self.ring.as_ptr() as *const f64;
            let fp = rp.add(2 * (p - m + 1));
            let bp = rp.add(2 * (p - 2 * m + 1));
            fir_ungerade_stereo_fma(self.seite_2x.as_ptr(), m, fp, bp)
        }
    }

    #[inline(always)]
    fn ungerade(&self) -> [f64; 2] {
        let m = self.m;
        let p = self.pos + self.cap;
        #[cfg(target_arch = "x86_64")]
        if self.avx2_fma && m > 4 {
            return unsafe {
                let rp = self.ring.as_ptr() as *const f64;
                fir_ungerade_stereo_fma(self.seite_2x.as_ptr(), m, rp.add(2 * (p - m + 1)), rp.add(2 * (p - 2 * m + 1)))
            };
        }
        let fwd = &self.ring[p - m + 1..p + 1];
        let bwd = &self.ring[p - 2 * m + 1..p - m + 1];
        fir_ungerade_stereo_skalar(&self.seite_2x, m, fwd, bwd)
    }

    fn zuruecksetzen(&mut self) {
        self.ring.fill([0.0; 2]);
        self.pos = 0;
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

    #[inline(always)]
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

/// Stereo-gepaarter Aufwärtstaster 1× → 2×, linearphasig.
#[derive(Clone, Debug)]
pub struct Hoch2FirStereo {
    k: FirKernStereo,
}

impl Hoch2FirStereo {
    pub fn neu(sperr_db: f64, uebergang: f64) -> Hoch2FirStereo {
        Hoch2FirStereo { k: FirKernStereo::neu(sperr_db, uebergang) }
    }

    pub fn latenz(&self) -> usize {
        (self.k.laenge() - 1) / 2
    }

    /// Ein Stereo-Sample `[L, R]` → zwei Stereo-Samples der doppelten Rate (zeitlich geordnet).
    #[inline(always)]
    pub fn schritt(&mut self, x: [f64; 2]) -> [[f64; 2]; 2] {
        self.k.schieben(x);
        let u = self.k.ungerade();
        let m = self.k.alt(self.k.m - 1);
        [[2.0 * u[0], 2.0 * u[1]], m]
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,fma")]
    #[inline]
    unsafe fn schritt_fma(&mut self, x: [f64; 2]) -> [[f64; 2]; 2] {
        self.k.schieben(x);
        let u = unsafe { self.k.ungerade_fma() };
        let m = self.k.alt(self.k.m - 1);
        [[2.0 * u[0], 2.0 * u[1]], m]
    }

    /// Register-gepinnter FMA-Blocklauf für kurze Stufen (`m == 4` oder `m == 5`, z. B. 8×..32×-Kaskade):
    /// hält den gesamten Verzögerungszustand komplett in XMM-Registern (0 Ring-Zugriffe!).
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,fma")]
    #[inline]
    unsafe fn schritt_block_fma(&mut self, ein: &[[f64; 2]], aus: &mut [[f64; 2]]) {
        use std::arch::x86_64::*;
        let n = ein.len();
        if self.k.m == 5 && n >= 2 {
            unsafe {
                let hp = self.k.seite_2x.as_ptr();
                let zwei = _mm_set1_pd(2.0);
                let mut r1 = _mm_loadu_pd(self.k.alt(0).as_ptr());
                let mut r2 = _mm_loadu_pd(self.k.alt(1).as_ptr());
                let mut r3 = _mm_loadu_pd(self.k.alt(2).as_ptr());
                let mut r4 = _mm_loadu_pd(self.k.alt(3).as_ptr());
                let mut r5 = _mm_loadu_pd(self.k.alt(4).as_ptr());
                let mut r6 = _mm_loadu_pd(self.k.alt(5).as_ptr());
                let mut r7 = _mm_loadu_pd(self.k.alt(6).as_ptr());
                let mut r8 = _mm_loadu_pd(self.k.alt(7).as_ptr());
                let mut r9 = _mm_loadu_pd(self.k.alt(8).as_ptr());
                let ep = ein.as_ptr() as *const f64;
                let ap = aus.as_mut_ptr() as *mut f64;
                for i in 0..n {
                    let r0 = _mm_loadu_pd(ep.add(2 * i));
                    let s0 = _mm_mul_pd(_mm_loadu_pd(hp), _mm_add_pd(r4, r5));
                    let s1 = _mm_mul_pd(_mm_loadu_pd(hp.add(2)), _mm_add_pd(r3, r6));
                    let s0 = _mm_fmadd_pd(_mm_loadu_pd(hp.add(4)), _mm_add_pd(r2, r7), s0);
                    let s1 = _mm_fmadd_pd(_mm_loadu_pd(hp.add(6)), _mm_add_pd(r1, r8), s1);
                    let s0 = _mm_fmadd_pd(_mm_loadu_pd(hp.add(8)), _mm_add_pd(r0, r9), s0);
                    let u2 = _mm_mul_pd(zwei, _mm_add_pd(s0, s1));
                    _mm_storeu_pd(ap.add(4 * i), u2);
                    _mm_storeu_pd(ap.add(4 * i + 2), r4);
                    r9 = r8;
                    r8 = r7;
                    r7 = r6;
                    r6 = r5;
                    r5 = r4;
                    r4 = r3;
                    r3 = r2;
                    r2 = r1;
                    r1 = r0;
                }
                let cap = self.k.cap;
                let rp = self.k.ring.as_mut_ptr() as *mut f64;
                for (k, v) in [(9, r1), (8, r2), (7, r3), (6, r4), (5, r5), (4, r6), (3, r7), (2, r8), (1, r9)] {
                    _mm_storeu_pd(rp.add(2 * k), v);
                    _mm_storeu_pd(rp.add(2 * (cap + k)), v);
                }
                self.k.pos = 9;
            }
            return;
        }
        if self.k.m == 4 && n >= 2 {
            unsafe {
                let hp = self.k.seite_2x.as_ptr();
                let h0 = _mm_loadu_pd(hp);
                let h1 = _mm_loadu_pd(hp.add(2));
                let h2 = _mm_loadu_pd(hp.add(4));
                let h3 = _mm_loadu_pd(hp.add(6));
                let zwei = _mm_set1_pd(2.0);
                let mut r1 = _mm_loadu_pd(self.k.alt(0).as_ptr());
                let mut r2 = _mm_loadu_pd(self.k.alt(1).as_ptr());
                let mut r3 = _mm_loadu_pd(self.k.alt(2).as_ptr());
                let mut r4 = _mm_loadu_pd(self.k.alt(3).as_ptr());
                let mut r5 = _mm_loadu_pd(self.k.alt(4).as_ptr());
                let mut r6 = _mm_loadu_pd(self.k.alt(5).as_ptr());
                let mut r7 = _mm_loadu_pd(self.k.alt(6).as_ptr());
                let ep = ein.as_ptr() as *const f64;
                let ap = aus.as_mut_ptr() as *mut f64;
                for i in 0..n {
                    let r0 = _mm_loadu_pd(ep.add(2 * i));
                    let s0 = _mm_mul_pd(h0, _mm_add_pd(r3, r4));
                    let s1 = _mm_mul_pd(h1, _mm_add_pd(r2, r5));
                    let s0 = _mm_fmadd_pd(h2, _mm_add_pd(r1, r6), s0);
                    let s1 = _mm_fmadd_pd(h3, _mm_add_pd(r0, r7), s1);
                    let u2 = _mm_mul_pd(zwei, _mm_add_pd(s0, s1));
                    _mm_storeu_pd(ap.add(4 * i), u2);
                    _mm_storeu_pd(ap.add(4 * i + 2), r3);
                    r7 = r6;
                    r6 = r5;
                    r5 = r4;
                    r4 = r3;
                    r3 = r2;
                    r2 = r1;
                    r1 = r0;
                }
                let cap = self.k.cap;
                let rp = self.k.ring.as_mut_ptr() as *mut f64;
                // r1..r7 sind die neuesten 7 Samples (r1 = jüngstes); bei `pos = 7` liegen sie auf 7..=1
                _mm_storeu_pd(rp.add(2 * 7), r1);
                _mm_storeu_pd(rp.add(2 * (cap + 7)), r1);
                _mm_storeu_pd(rp.add(2 * 6), r2);
                _mm_storeu_pd(rp.add(2 * (cap + 6)), r2);
                _mm_storeu_pd(rp.add(2 * 5), r3);
                _mm_storeu_pd(rp.add(2 * (cap + 5)), r3);
                _mm_storeu_pd(rp.add(2 * 4), r4);
                _mm_storeu_pd(rp.add(2 * (cap + 4)), r4);
                _mm_storeu_pd(rp.add(2 * 3), r5);
                _mm_storeu_pd(rp.add(2 * (cap + 3)), r5);
                _mm_storeu_pd(rp.add(2 * 2), r6);
                _mm_storeu_pd(rp.add(2 * (cap + 2)), r6);
                _mm_storeu_pd(rp.add(2 * 1), r7);
                _mm_storeu_pd(rp.add(2 * (cap + 1)), r7);
                self.k.pos = 7;
            }
            return;
        }
        for i in 0..n {
            let [a, b] = unsafe { self.schritt_fma(ein[i]) };
            aus[2 * i] = a;
            aus[2 * i + 1] = b;
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn schritt_stueck_avx2(&mut self, ein: &[[f64; 2]], aus: &mut [[f64; 2]]) {
        for (i, &x) in ein.iter().enumerate() {
            let [a, b] = unsafe { self.schritt_fma(x) };
            aus[2 * i] = a;
            aus[2 * i + 1] = b;
        }
    }

    /// Blockweises Hochtasten (`aus.len() >= 2 * ein.len()`): ein AVX2+FMA-Eintritt für den ganzen Block.
    #[inline]
    pub fn schritt_stueck(&mut self, ein: &[[f64; 2]], aus: &mut [[f64; 2]]) {
        #[cfg(target_arch = "x86_64")]
        if self.k.avx2_fma {
            unsafe { self.schritt_stueck_avx2(ein, aus) };
            return;
        }
        for (i, &x) in ein.iter().enumerate() {
            let [a, b] = self.schritt(x);
            aus[2 * i] = a;
            aus[2 * i + 1] = b;
        }
    }

    pub fn zuruecksetzen(&mut self) {
        self.k.zuruecksetzen();
    }
}

/// Abwärtstaster 2× → 1×, linearphasig. Reserviert beim Anlegen.
#[derive(Clone, Debug)]
pub struct Runter2Fir {
    k: FirKern,
    /// Verzögerung für den Zweig des mittleren Koeffizienten (exakte Länge `m`)
    mitte: Box<[f64]>,
    mpos: usize,
}

impl Runter2Fir {
    pub fn neu(sperr_db: f64, uebergang: f64) -> Runter2Fir {
        let k = FirKern::neu(sperr_db, uebergang);
        let lang = k.seite.len().max(1);
        Runter2Fir { k, mitte: vec![0.0; lang].into_boxed_slice(), mpos: 0 }
    }

    /// Verzögerung dieses Filters in Samples der **hohen** Rate: `(N − 1) / 2`.
    pub fn latenz(&self) -> usize {
        (self.k.laenge() - 1) / 2
    }

    #[inline(always)]
    pub fn schritt(&mut self, x: [f64; 2]) -> f64 {
        // Polyphasen: das erste Sample jedes Paars trifft die Koeffizienten abseits der Mitte,
        // das zweite (um die halbe Filterlänge verzögert) den mittleren. So ist die Verzögerung
        // des Rundwegs mit `Hoch2Fir` eine ganze Zahl von Samples der niedrigen Rate.
        self.k.schieben(x[0]);
        let mitte = self.mitte[self.mpos];
        self.mitte[self.mpos] = x[1];
        self.mpos += 1;
        if self.mpos == self.mitte.len() {
            self.mpos = 0;
        }
        0.5 * mitte + self.k.ungerade()
    }

    pub fn zuruecksetzen(&mut self) {
        self.k.zuruecksetzen();
        self.mitte.fill(0.0);
        self.mpos = 0;
    }
}

/// Stereo-gepaarter Abwärtstaster 2× → 1×, linearphasig.
#[derive(Clone, Debug)]
pub struct Runter2FirStereo {
    k: FirKernStereo,
    mitte: Box<[[f64; 2]]>,
    mpos: usize,
}

impl Runter2FirStereo {
    pub fn neu(sperr_db: f64, uebergang: f64) -> Runter2FirStereo {
        let k = FirKernStereo::neu(sperr_db, uebergang);
        let lang = k.m.max(1);
        Runter2FirStereo { k, mitte: vec![[0.0; 2]; lang].into_boxed_slice(), mpos: 0 }
    }

    pub fn latenz(&self) -> usize {
        (self.k.laenge() - 1) / 2
    }

    /// Zwei Stereo-Samples `[s0, s1]` der doppelten Rate → ein Stereo-Sample der Basisrate.
    #[inline(always)]
    pub fn schritt(&mut self, x: [[f64; 2]; 2]) -> [f64; 2] {
        self.k.schieben(x[0]);
        let mitte = self.mitte[self.mpos];
        self.mitte[self.mpos] = x[1];
        self.mpos += 1;
        if self.mpos == self.mitte.len() {
            self.mpos = 0;
        }
        let u = self.k.ungerade();
        [0.5 * mitte[0] + u[0], 0.5 * mitte[1] + u[1]]
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,fma")]
    #[inline]
    unsafe fn schritt_fma(&mut self, x: [[f64; 2]; 2]) -> [f64; 2] {
        self.k.schieben(x[0]);
        let mitte = self.mitte[self.mpos];
        self.mitte[self.mpos] = x[1];
        self.mpos += 1;
        if self.mpos == self.mitte.len() {
            self.mpos = 0;
        }
        let u = unsafe { self.k.ungerade_fma() };
        [0.5 * mitte[0] + u[0], 0.5 * mitte[1] + u[1]]
    }

    /// Register-gepinnter FMA-Blocklauf für kurze Abwärtsstufen (`m == 4` oder `m == 5`): 0 Ring-Zugriffe!
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,fma")]
    #[inline]
    unsafe fn schritt_block_fma(&mut self, ein: &[[f64; 2]], aus: &mut [[f64; 2]]) {
        use std::arch::x86_64::*;
        let n = aus.len();
        if self.k.m == 5 && n >= 2 {
            unsafe {
                let hp = self.k.seite_2x.as_ptr();
                let halb = _mm_set1_pd(0.5);
                let mut r1 = _mm_loadu_pd(self.k.alt(0).as_ptr());
                let mut r2 = _mm_loadu_pd(self.k.alt(1).as_ptr());
                let mut r3 = _mm_loadu_pd(self.k.alt(2).as_ptr());
                let mut r4 = _mm_loadu_pd(self.k.alt(3).as_ptr());
                let mut r5 = _mm_loadu_pd(self.k.alt(4).as_ptr());
                let mut r6 = _mm_loadu_pd(self.k.alt(5).as_ptr());
                let mut r7 = _mm_loadu_pd(self.k.alt(6).as_ptr());
                let mut r8 = _mm_loadu_pd(self.k.alt(7).as_ptr());
                let mut r9 = _mm_loadu_pd(self.k.alt(8).as_ptr());
                let mp = self.mpos;
                let idx5 = |k: usize| { let s = mp + k; if s >= 5 { s - 5 } else { s } };
                let mut m0 = _mm_loadu_pd(self.mitte[idx5(0)].as_ptr());
                let mut m1 = _mm_loadu_pd(self.mitte[idx5(1)].as_ptr());
                let mut m2 = _mm_loadu_pd(self.mitte[idx5(2)].as_ptr());
                let mut m3 = _mm_loadu_pd(self.mitte[idx5(3)].as_ptr());
                let mut m4 = _mm_loadu_pd(self.mitte[idx5(4)].as_ptr());
                let ep = ein.as_ptr() as *const f64;
                let ap = aus.as_mut_ptr() as *mut f64;
                for i in 0..n {
                    let r0 = _mm_loadu_pd(ep.add(4 * i));
                    let x1 = _mm_loadu_pd(ep.add(4 * i + 2));
                    let s0 = _mm_mul_pd(_mm_loadu_pd(hp), _mm_add_pd(r4, r5));
                    let s1 = _mm_mul_pd(_mm_loadu_pd(hp.add(2)), _mm_add_pd(r3, r6));
                    let s0 = _mm_fmadd_pd(_mm_loadu_pd(hp.add(4)), _mm_add_pd(r2, r7), s0);
                    let s1 = _mm_fmadd_pd(_mm_loadu_pd(hp.add(6)), _mm_add_pd(r1, r8), s1);
                    let s0 = _mm_fmadd_pd(_mm_loadu_pd(hp.add(8)), _mm_add_pd(r0, r9), s0);
                    let y = _mm_fmadd_pd(halb, m0, _mm_add_pd(s0, s1));
                    _mm_storeu_pd(ap.add(2 * i), y);
                    r9 = r8;
                    r8 = r7;
                    r7 = r6;
                    r6 = r5;
                    r5 = r4;
                    r4 = r3;
                    r3 = r2;
                    r2 = r1;
                    r1 = r0;
                    m0 = m1;
                    m1 = m2;
                    m2 = m3;
                    m3 = m4;
                    m4 = x1;
                }
                let cap = self.k.cap;
                let rp = self.k.ring.as_mut_ptr() as *mut f64;
                for (k, v) in [(9, r1), (8, r2), (7, r3), (6, r4), (5, r5), (4, r6), (3, r7), (2, r8), (1, r9)] {
                    _mm_storeu_pd(rp.add(2 * k), v);
                    _mm_storeu_pd(rp.add(2 * (cap + k)), v);
                }
                self.k.pos = 9;
                let mtp = self.mitte.as_mut_ptr() as *mut f64;
                for (k, v) in [(0, m0), (1, m1), (2, m2), (3, m3), (4, m4)] {
                    _mm_storeu_pd(mtp.add(2 * k), v);
                }
                self.mpos = 0;
            }
            return;
        }
        if self.k.m == 4 && n >= 2 {
            unsafe {
                let hp = self.k.seite_2x.as_ptr();
                let h0 = _mm_loadu_pd(hp);
                let h1 = _mm_loadu_pd(hp.add(2));
                let h2 = _mm_loadu_pd(hp.add(4));
                let h3 = _mm_loadu_pd(hp.add(6));
                let halb = _mm_set1_pd(0.5);
                let mut r1 = _mm_loadu_pd(self.k.alt(0).as_ptr());
                let mut r2 = _mm_loadu_pd(self.k.alt(1).as_ptr());
                let mut r3 = _mm_loadu_pd(self.k.alt(2).as_ptr());
                let mut r4 = _mm_loadu_pd(self.k.alt(3).as_ptr());
                let mut r5 = _mm_loadu_pd(self.k.alt(4).as_ptr());
                let mut r6 = _mm_loadu_pd(self.k.alt(5).as_ptr());
                let mut r7 = _mm_loadu_pd(self.k.alt(6).as_ptr());
                let mp = self.mpos;
                let mut m0 = _mm_loadu_pd(self.mitte[mp].as_ptr());
                let mut m1 = _mm_loadu_pd(self.mitte[(mp + 1) & 3].as_ptr());
                let mut m2 = _mm_loadu_pd(self.mitte[(mp + 2) & 3].as_ptr());
                let mut m3 = _mm_loadu_pd(self.mitte[(mp + 3) & 3].as_ptr());
                let ep = ein.as_ptr() as *const f64;
                let ap = aus.as_mut_ptr() as *mut f64;
                for i in 0..n {
                    let r0 = _mm_loadu_pd(ep.add(4 * i));
                    let x1 = _mm_loadu_pd(ep.add(4 * i + 2));
                    let s0 = _mm_mul_pd(h0, _mm_add_pd(r3, r4));
                    let s1 = _mm_mul_pd(h1, _mm_add_pd(r2, r5));
                    let s0 = _mm_fmadd_pd(h2, _mm_add_pd(r1, r6), s0);
                    let s1 = _mm_fmadd_pd(h3, _mm_add_pd(r0, r7), s1);
                    let u = _mm_add_pd(s0, s1);
                    let y = _mm_fmadd_pd(halb, m0, u);
                    _mm_storeu_pd(ap.add(2 * i), y);
                    r7 = r6;
                    r6 = r5;
                    r5 = r4;
                    r4 = r3;
                    r3 = r2;
                    r2 = r1;
                    r1 = r0;
                    m0 = m1;
                    m1 = m2;
                    m2 = m3;
                    m3 = x1;
                }
                let cap = self.k.cap;
                let rp = self.k.ring.as_mut_ptr() as *mut f64;
                _mm_storeu_pd(rp.add(2 * 7), r1);
                _mm_storeu_pd(rp.add(2 * (cap + 7)), r1);
                _mm_storeu_pd(rp.add(2 * 6), r2);
                _mm_storeu_pd(rp.add(2 * (cap + 6)), r2);
                _mm_storeu_pd(rp.add(2 * 5), r3);
                _mm_storeu_pd(rp.add(2 * (cap + 5)), r3);
                _mm_storeu_pd(rp.add(2 * 4), r4);
                _mm_storeu_pd(rp.add(2 * (cap + 4)), r4);
                _mm_storeu_pd(rp.add(2 * 3), r5);
                _mm_storeu_pd(rp.add(2 * (cap + 3)), r5);
                _mm_storeu_pd(rp.add(2 * 2), r6);
                _mm_storeu_pd(rp.add(2 * (cap + 2)), r6);
                _mm_storeu_pd(rp.add(2 * 1), r7);
                _mm_storeu_pd(rp.add(2 * (cap + 1)), r7);
                self.k.pos = 7;
                let mtp = self.mitte.as_mut_ptr() as *mut f64;
                _mm_storeu_pd(mtp, m0);
                _mm_storeu_pd(mtp.add(2), m1);
                _mm_storeu_pd(mtp.add(4), m2);
                _mm_storeu_pd(mtp.add(6), m3);
                self.mpos = 0;
            }
            return;
        }
        for i in 0..n {
            aus[i] = unsafe { self.schritt_fma([ein[2 * i], ein[2 * i + 1]]) };
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn schritt_stueck_avx2(&mut self, ein: &[[f64; 2]], aus: &mut [[f64; 2]]) {
        for (i, y) in aus.iter_mut().enumerate() {
            *y = unsafe { self.schritt_fma([ein[2 * i], ein[2 * i + 1]]) };
        }
    }

    /// Blockweises Runtertasten (`ein.len() >= 2 * aus.len()`): ein AVX2+FMA-Eintritt für den ganzen Block.
    #[inline]
    pub fn schritt_stueck(&mut self, ein: &[[f64; 2]], aus: &mut [[f64; 2]]) {
        #[cfg(target_arch = "x86_64")]
        if self.k.avx2_fma {
            unsafe { self.schritt_stueck_avx2(ein, aus) };
            return;
        }
        for (i, y) in aus.iter_mut().enumerate() {
            *y = self.schritt([ein[2 * i], ein[2 * i + 1]]);
        }
    }

    pub fn zuruecksetzen(&mut self) {
        self.k.zuruecksetzen();
        self.mitte.fill([0.0; 2]);
        self.mpos = 0;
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
    /// Ping-Pong-Wechsel zwischen `aus` und `tmp` spart alle Zwischen-`copy_from_slice`s.
    #[inline]
    pub fn schritt(&mut self, x: f64, stufen: usize, aus: &mut [f64; KASKADE_FAKTOR]) {
        let k = stufen.min(KASKADE_STUFEN);
        if k == 0 {
            aus[0] = x;
            return;
        }
        let mut tmp = [0.0f64; KASKADE_FAKTOR / 2];
        // Parität so wählen, dass die letzte Stufe direkt in `aus` schreibt
        let mut quelle_in_aus = k % 2 == 0;
        if quelle_in_aus {
            aus[0] = x;
        } else {
            tmp[0] = x;
        }
        let mut anzahl = 1usize;
        for stufe in self.stufen.iter_mut().take(k) {
            if quelle_in_aus {
                for i in 0..anzahl {
                    let [a, b] = stufe.schritt(aus[i]);
                    tmp[2 * i] = a;
                    tmp[2 * i + 1] = b;
                }
            } else {
                for i in 0..anzahl {
                    let [a, b] = stufe.schritt(tmp[i]);
                    aus[2 * i] = a;
                    aus[2 * i + 1] = b;
                }
            }
            anzahl *= 2;
            quelle_in_aus = !quelle_in_aus;
        }
    }

    pub fn zuruecksetzen(&mut self) {
        for s in self.stufen.iter_mut() {
            s.zuruecksetzen();
        }
    }
}

/// Stereo-gepaarter linearphasiger Aufwärtstaster 1× → 2^k (k = 1 … 5).
#[derive(Clone, Debug)]
pub struct KaskadeHochStereo {
    stufen: [Hoch2FirStereo; KASKADE_STUFEN],
}

impl KaskadeHochStereo {
    pub fn neu(abtastrate: f64) -> KaskadeHochStereo {
        KaskadeHochStereo { stufen: std::array::from_fn(|i| Hoch2FirStereo::neu(KASKADE_SPERR_DB, kaskade_uebergang(i + 1, abtastrate))) }
    }

    /// Ein Stereo-Sample → `2^stufen` Stereo-Samples in `aus[..2^stufen]` (zeitlich geordnet).
    #[inline]
    pub fn schritt(&mut self, x: [f64; 2], stufen: usize, aus: &mut [[f64; 2]; KASKADE_FAKTOR]) {
        let k = stufen.min(KASKADE_STUFEN);
        if k == 0 {
            aus[0] = x;
            return;
        }
        #[cfg(target_arch = "x86_64")]
        if self.stufen[0].k.avx2_fma {
            // Ein einziger AVX2+FMA-Eintritt für alle Stufen: keine `vzeroupper`-Übergänge!
            unsafe { self.schritt_avx2(x, k, aus) };
            return;
        }
        let mut tmp = [[0.0f64; 2]; KASKADE_FAKTOR / 2];
        let mut quelle_in_aus = k % 2 == 0;
        if quelle_in_aus {
            aus[0] = x;
        } else {
            tmp[0] = x;
        }
        let mut anzahl = 1usize;
        for stufe in self.stufen.iter_mut().take(k) {
            if quelle_in_aus {
                for i in 0..anzahl {
                    let [a, b] = stufe.schritt(aus[i]);
                    tmp[2 * i] = a;
                    tmp[2 * i + 1] = b;
                }
            } else {
                for i in 0..anzahl {
                    let [a, b] = stufe.schritt(tmp[i]);
                    aus[2 * i] = a;
                    aus[2 * i + 1] = b;
                }
            }
            anzahl *= 2;
            quelle_in_aus = !quelle_in_aus;
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn schritt_avx2(&mut self, x: [f64; 2], k: usize, aus: &mut [[f64; 2]; KASKADE_FAKTOR]) {
        if k == 1 {
            let [a, b] = unsafe { self.stufen[0].schritt_fma(x) };
            aus[0] = a;
            aus[1] = b;
            return;
        }
        let mut tmp = [[0.0f64; 2]; KASKADE_FAKTOR / 2];
        let mut quelle_in_aus = k % 2 == 0;
        if quelle_in_aus {
            aus[0] = x;
        } else {
            tmp[0] = x;
        }
        let mut anzahl = 1usize;
        for stufe in self.stufen.iter_mut().take(k) {
            if quelle_in_aus {
                unsafe { stufe.schritt_block_fma(&aus[..anzahl], &mut tmp[..2 * anzahl]) };
            } else {
                unsafe { stufe.schritt_block_fma(&tmp[..anzahl], &mut aus[..2 * anzahl]) };
            }
            anzahl *= 2;
            quelle_in_aus = !quelle_in_aus;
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
        if k == 0 {
            return ein[0];
        }
        if k == 1 {
            return self.stufen[0].schritt([ein[0], ein[1]]);
        }
        let mut buf = [0.0f64; KASKADE_FAKTOR / 2];
        let mut anzahl = 1usize << (k - 1);
        let erste = &mut self.stufen[k - 1];
        for i in 0..anzahl {
            buf[i] = erste.schritt([ein[2 * i], ein[2 * i + 1]]);
        }
        for stufe in self.stufen[..k - 1].iter_mut().rev() {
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

/// Stereo-gepaarter linearphasiger Abwärtstaster 2^k → 1×, Gegenstück zu [`KaskadeHochStereo`].
#[derive(Clone, Debug)]
pub struct KaskadeRunterStereo {
    stufen: [Runter2FirStereo; KASKADE_STUFEN],
}

impl KaskadeRunterStereo {
    pub fn neu(abtastrate: f64) -> KaskadeRunterStereo {
        KaskadeRunterStereo { stufen: std::array::from_fn(|i| Runter2FirStereo::neu(KASKADE_SPERR_DB, kaskade_uebergang(i + 1, abtastrate))) }
    }

    /// `2^stufen` Stereo-Samples der hohen Rate → ein Stereo-Sample der Basisrate.
    #[inline]
    pub fn schritt(&mut self, ein: &[[f64; 2]; KASKADE_FAKTOR], stufen: usize) -> [f64; 2] {
        let k = stufen.min(KASKADE_STUFEN);
        if k == 0 {
            return ein[0];
        }
        #[cfg(target_arch = "x86_64")]
        if self.stufen[0].k.avx2_fma {
            return unsafe { self.schritt_avx2(ein, k) };
        }
        if k == 1 {
            return self.stufen[0].schritt([ein[0], ein[1]]);
        }
        let mut buf = [[0.0f64; 2]; KASKADE_FAKTOR / 2];
        let mut anzahl = 1usize << (k - 1);
        let erste = &mut self.stufen[k - 1];
        for i in 0..anzahl {
            buf[i] = erste.schritt([ein[2 * i], ein[2 * i + 1]]);
        }
        for stufe in self.stufen[..k - 1].iter_mut().rev() {
            anzahl /= 2;
            for i in 0..anzahl {
                buf[i] = stufe.schritt([buf[2 * i], buf[2 * i + 1]]);
            }
        }
        buf[0]
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn schritt_avx2(&mut self, ein: &[[f64; 2]; KASKADE_FAKTOR], k: usize) -> [f64; 2] {
        if k == 1 {
            return unsafe { self.stufen[0].schritt_fma([ein[0], ein[1]]) };
        }
        let mut buf = [[0.0f64; 2]; KASKADE_FAKTOR / 2];
        let mut anzahl = 1usize << (k - 1);
        let erste = &mut self.stufen[k - 1];
        unsafe { erste.schritt_block_fma(&ein[..2 * anzahl], &mut buf[..anzahl]) };
        let mut tmp = [[0.0f64; 2]; KASKADE_FAKTOR / 4];
        let mut in_buf = true;
        for stufe in self.stufen[..k - 1].iter_mut().rev() {
            anzahl /= 2;
            if in_buf {
                unsafe { stufe.schritt_block_fma(&buf[..2 * anzahl], &mut tmp[..anzahl]) };
            } else {
                unsafe { stufe.schritt_block_fma(&tmp[..2 * anzahl], &mut buf[..anzahl]) };
            }
            in_buf = !in_buf;
        }
        if in_buf { buf[0] } else { tmp[0] }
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

    #[test]
    fn stereo_fir_und_kaskade_stimmen_mit_mono_ueberein_und_sind_dual_mono_bitgleich() {
        let fs = 48_000.0;
        for stufen in 1..=KASKADE_STUFEN {
            let n = 1usize << stufen;
            let mut hm0 = KaskadeHoch::neu(fs);
            let mut hm1 = KaskadeHoch::neu(fs);
            let mut rm0 = KaskadeRunter::neu(fs);
            let mut rm1 = KaskadeRunter::neu(fs);
            let mut hs = KaskadeHochStereo::neu(fs);
            let mut rs = KaskadeRunterStereo::neu(fs);
            for i in 0..512 {
                let xl = (0.17 * i as f64).sin() + 0.3 * (0.71 * i as f64).cos();
                let xr = (0.29 * i as f64).cos() - 0.4 * (0.53 * i as f64).sin();
                let mut ml = [0.0; KASKADE_FAKTOR];
                let mut mr = [0.0; KASKADE_FAKTOR];
                let mut st = [[0.0; 2]; KASKADE_FAKTOR];
                hm0.schritt(xl, stufen, &mut ml);
                hm1.schritt(xr, stufen, &mut mr);
                hs.schritt([xl, xr], stufen, &mut st);
                for j in 0..n {
                    assert!((st[j][0] - ml[j]).abs() < 1e-14, "stufen {stufen} i {i} j {j} L");
                    assert!((st[j][1] - mr[j]).abs() < 1e-14, "stufen {stufen} i {i} j {j} R");
                }
                let yl = rm0.schritt(&ml, stufen);
                let yr = rm1.schritt(&mr, stufen);
                let ys = rs.schritt(&st, stufen);
                assert!((ys[0] - yl).abs() < 1e-14, "runter stufen {stufen} i {i} L");
                assert!((ys[1] - yr).abs() < 1e-14, "runter stufen {stufen} i {i} R");
            }
            // Dual-Mono (L == R): bitgleich!
            hs.zuruecksetzen();
            rs.zuruecksetzen();
            for i in 0..256 {
                let x = (0.31 * i as f64).sin();
                let mut st = [[0.0; 2]; KASKADE_FAKTOR];
                hs.schritt([x, x], stufen, &mut st);
                for j in 0..n {
                    assert_eq!(st[j][0].to_bits(), st[j][1].to_bits(), "dual-mono hoch stufen {stufen}");
                }
                let y = rs.schritt(&st, stufen);
                assert_eq!(y[0].to_bits(), y[1].to_bits(), "dual-mono runter stufen {stufen}");
            }
        }
    }
}
