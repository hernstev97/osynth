//! Größter Betrag der Spaltensummen einer Detektor-Tabelle: der Rechenkern der
//! Spitzendetektoren ([`super::spitzen`]).
//!
//! Ein Detektor rechnet je Sample für jede seiner Lagen zwischen zwei Samples
//! `Σ_j tab[j][p] · h[j]` (`p`: Lage, `j`: Stützstelle) und nimmt den größten Betrag. Das sind
//! je Kanal und Sample 96 bis 512 Produkte, viermal im Signalweg: gemessen der größte Posten
//! der Rechenzeit des Limiters (`docs/messungen/messplatz/l-limiter/bericht.md`, Abschnitt
//! Rechenzeit).
//!
//! ## Fassungen
//! * x86-64: SSE2 (Grundumfang) oder, wenn der Rechner es hat, AVX (halb so viele Schritte).
//! * sonst: gewöhnliche Schleife.
//!
//! Alle Fassungen addieren in derselben Reihenfolge und ohne zusammengezogenes
//! Multiplizieren-Addieren (kein FMA). Das Ergebnis ist damit auf jedem Rechner **bitgleich**
//! (Test `alle_fassungen_sind_bitgleich`): Ein Projekt klingt und exportiert überall gleich.
//!
//! * 64 Bit: eine Summe je Lage, Stützstelle für Stützstelle.
//! * 32 Bit (der lange Detektor mit 64 Stützstellen): vier Teilsummen je Lage, die Stützstelle
//!   `j` zählt zur Teilsumme `j mod 4`; am Ende `(t0 + t1) + (t2 + t3)`. Eine einzige Summe
//!   über 64 Glieder müsste auf jede Addition warten und kostete das Vierfache.
//!
//! Spalte 7 der Tabellen ist leer (Null) und trägt zum Maximum nichts bei.
//!
//! ## Echtzeit
//! Kein Speicher, kein Zustand. Ob AVX da ist, fragt [`Befehlssatz::erkennen`] einmal beim
//! Anlegen eines Detektors, nie im Audio-Thread.

/// Welche Fassung gerechnet wird. Nur über [`Befehlssatz::erkennen`] oder
/// [`Befehlssatz::grundumfang`] zu bekommen: `avx` ist nie wahr, wenn der Rechner kein AVX hat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Befehlssatz {
    avx: bool,
}

impl Befehlssatz {
    /// Fragt den Rechner (nicht im Audio-Thread aufrufen).
    pub fn erkennen() -> Befehlssatz {
        #[cfg(target_arch = "x86_64")]
        {
            Befehlssatz { avx: std::is_x86_feature_detected!("avx") }
        }
        #[cfg(not(target_arch = "x86_64"))]
        {
            Befehlssatz { avx: false }
        }
    }

    /// Die Fassung, die jeder Rechner kann (für Tests und Vergleiche).
    pub fn grundumfang() -> Befehlssatz {
        Befehlssatz { avx: false }
    }
}

/// Die letzten `N` Samples, das jüngste zuerst, ohne sie je Sample zu verschieben: ein Ring,
/// der jeden Wert zweimal führt, sodass die letzten `N` immer am Stück liegen.
///
/// (Verschieben wäre hier teuer: Die Summe liest gleich danach einzelne Werte aus dem eben
/// verschobenen Block, und der Prozessor muss auf das Schreiben warten. Gemessen: 19 statt
/// 10 ns je Sample für den Detektor mit zwölf Stützstellen.)
#[derive(Clone, Copy, Debug)]
pub struct Letzte<T, const N: usize> {
    h: [[T; N]; 2],
    pos: usize,
}

impl<T: Copy + Default, const N: usize> Letzte<T, N> {
    pub fn neu() -> Letzte<T, N> {
        Letzte { h: [[T::default(); N]; 2], pos: 0 }
    }

    /// Ein neues Sample; das älteste fällt heraus.
    #[inline]
    pub fn schieben(&mut self, x: T) {
        self.pos = if self.pos == 0 { N - 1 } else { self.pos - 1 };
        self.h[0][self.pos] = x;
        self.h[1][self.pos] = x;
    }

    /// `werte()[j]` ist das Sample vor `j` Schritten.
    #[inline]
    pub fn werte(&self) -> &[T; N] {
        match self.h.as_flattened()[self.pos..].first_chunk::<N>() {
            Some(w) => w,
            // (unerreichbar: `pos` ist immer kleiner als `N`)
            None => &self.h[0],
        }
    }

    /// Das Sample vor `j` Schritten (`j < N`).
    #[inline]
    pub fn alt(&self, j: usize) -> T {
        self.werte()[j]
    }

    pub fn leeren(&mut self) {
        self.h = [[T::default(); N]; 2];
        self.pos = 0;
    }
}

/// Größter Betrag der acht Spaltensummen `Σ_j tab[j][p] · h[j]`, 64 Bit.
#[inline]
pub fn groesste_f64<const N: usize>(tab: &[[f64; 8]; N], h: &[f64; N], satz: Befehlssatz) -> f64 {
    #[cfg(target_arch = "x86_64")]
    {
        if satz.avx {
            // SAFETY: `satz.avx` ist nur wahr, wenn `is_x86_feature_detected!("avx")` es war.
            unsafe { x86::f64_avx(tab, h) }
        } else {
            x86::f64_sse2(tab, h)
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        let _ = satz;
        allgemein_f64(tab, h)
    }
}

/// Größter Betrag der acht Spaltensummen `Σ_j tab[j][p] · h[j]`, 32 Bit.
#[inline]
pub fn groesste_f32<const N: usize>(tab: &[[f32; 8]; N], h: &[f32; N], satz: Befehlssatz) -> f32 {
    #[cfg(target_arch = "x86_64")]
    {
        if satz.avx {
            // SAFETY: `satz.avx` ist nur wahr, wenn `is_x86_feature_detected!("avx")` es war.
            unsafe { x86::f32_avx(tab, h) }
        } else {
            x86::f32_sse2(tab, h)
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        let _ = satz;
        allgemein_f32(tab, h)
    }
}

/// Die Rechnung als gewöhnliche Schleife: Vorgabe für die anderen Fassungen.
#[cfg_attr(target_arch = "x86_64", allow(dead_code))]
#[inline]
pub(super) fn allgemein_f64<const N: usize>(tab: &[[f64; 8]; N], h: &[f64; N]) -> f64 {
    let mut summe = [0.0f64; 8];
    for j in 0..N {
        let v = h[j];
        let zeile = &tab[j];
        for p in 0..8 {
            summe[p] += zeile[p] * v;
        }
    }
    summe.iter().fold(0.0, |m, s| m.max(s.abs()))
}

/// Wie [`allgemein_f64`], 32 Bit.
#[cfg_attr(target_arch = "x86_64", allow(dead_code))]
#[inline]
pub(super) fn allgemein_f32<const N: usize>(tab: &[[f32; 8]; N], h: &[f32; N]) -> f32 {
    let mut teil = [[0.0f32; 8]; 4];
    for j in 0..N {
        let v = h[j];
        let zeile = &tab[j];
        let s = &mut teil[j % 4];
        for p in 0..8 {
            s[p] += zeile[p] * v;
        }
    }
    (0..8).fold(0.0, |m, p| m.max(((teil[0][p] + teil[1][p]) + (teil[2][p] + teil[3][p])).abs()))
}

#[cfg(target_arch = "x86_64")]
mod x86 {
    use std::arch::x86_64::*;

    #[inline]
    pub fn f64_sse2<const N: usize>(tab: &[[f64; 8]; N], h: &[f64; N]) -> f64 {
        // SAFETY: SSE2 gehört auf x86-64 zum Grundumfang. Jede Zeile hat acht Werte; gelesen
        // werden je zwei ab den Stellen 0, 2, 4 und 6.
        unsafe {
            let mut a = [_mm_setzero_pd(); 4];
            for j in 0..N {
                let v = _mm_set1_pd(h[j]);
                let z = tab[j].as_ptr();
                a[0] = _mm_add_pd(a[0], _mm_mul_pd(_mm_loadu_pd(z), v));
                a[1] = _mm_add_pd(a[1], _mm_mul_pd(_mm_loadu_pd(z.add(2)), v));
                a[2] = _mm_add_pd(a[2], _mm_mul_pd(_mm_loadu_pd(z.add(4)), v));
                a[3] = _mm_add_pd(a[3], _mm_mul_pd(_mm_loadu_pd(z.add(6)), v));
            }
            // Betrag: das Vorzeichenbit löschen
            let betrag = _mm_castsi128_pd(_mm_set1_epi64x(i64::MAX));
            let m = _mm_max_pd(
                _mm_max_pd(_mm_and_pd(a[0], betrag), _mm_and_pd(a[1], betrag)),
                _mm_max_pd(_mm_and_pd(a[2], betrag), _mm_and_pd(a[3], betrag)),
            );
            _mm_cvtsd_f64(_mm_max_sd(m, _mm_unpackhi_pd(m, m)))
        }
    }

    /// # Safety
    /// Nur aufrufen, wenn der Rechner AVX hat.
    #[target_feature(enable = "avx")]
    pub unsafe fn f64_avx<const N: usize>(tab: &[[f64; 8]; N], h: &[f64; N]) -> f64 {
        // SAFETY: AVX sichert der Aufrufer zu. Jede Zeile hat acht Werte; gelesen werden je
        // vier ab den Stellen 0 und 4.
        unsafe {
            let mut a = [_mm256_setzero_pd(); 2];
            for j in 0..N {
                let v = _mm256_set1_pd(h[j]);
                let z = tab[j].as_ptr();
                a[0] = _mm256_add_pd(a[0], _mm256_mul_pd(_mm256_loadu_pd(z), v));
                a[1] = _mm256_add_pd(a[1], _mm256_mul_pd(_mm256_loadu_pd(z.add(4)), v));
            }
            let betrag = _mm256_castsi256_pd(_mm256_set1_epi64x(i64::MAX));
            let m = _mm256_max_pd(_mm256_and_pd(a[0], betrag), _mm256_and_pd(a[1], betrag));
            let m = _mm_max_pd(_mm256_castpd256_pd128(m), _mm256_extractf128_pd(m, 1));
            _mm_cvtsd_f64(_mm_max_sd(m, _mm_unpackhi_pd(m, m)))
        }
    }

    #[inline]
    pub fn f32_sse2<const N: usize>(tab: &[[f32; 8]; N], h: &[f32; N]) -> f32 {
        // SAFETY: SSE gehört auf x86-64 zum Grundumfang. Jede Zeile hat acht Werte; gelesen
        // werden je vier ab den Stellen 0 und 4.
        unsafe {
            // vier Teilsummen (Stützstelle j zählt zu j mod 4), jede in zwei Hälften
            // (die Teilsummen als einzelne Variablen: so bleiben sie in Registern)
            let (mut a0, mut a1, mut a2, mut a3) = (_mm_setzero_ps(), _mm_setzero_ps(), _mm_setzero_ps(), _mm_setzero_ps());
            let (mut b0, mut b1, mut b2, mut b3) = (_mm_setzero_ps(), _mm_setzero_ps(), _mm_setzero_ps(), _mm_setzero_ps());
            let glied = |j: usize| {
                let v = _mm_set1_ps(h[j]);
                let z = tab[j].as_ptr();
                (_mm_mul_ps(_mm_loadu_ps(z), v), _mm_mul_ps(_mm_loadu_ps(z.add(4)), v))
            };
            let mut j = 0;
            while j + 4 <= N {
                let (p0, p1, p2, p3) = (glied(j), glied(j + 1), glied(j + 2), glied(j + 3));
                a0 = _mm_add_ps(a0, p0.0);
                b0 = _mm_add_ps(b0, p0.1);
                a1 = _mm_add_ps(a1, p1.0);
                b1 = _mm_add_ps(b1, p1.1);
                a2 = _mm_add_ps(a2, p2.0);
                b2 = _mm_add_ps(b2, p2.1);
                a3 = _mm_add_ps(a3, p3.0);
                b3 = _mm_add_ps(b3, p3.1);
                j += 4;
            }
            // Rest (wenn die Zahl der Stützstellen kein Vielfaches von 4 ist)
            if j < N {
                let p = glied(j);
                a0 = _mm_add_ps(a0, p.0);
                b0 = _mm_add_ps(b0, p.1);
            }
            if j + 1 < N {
                let p = glied(j + 1);
                a1 = _mm_add_ps(a1, p.0);
                b1 = _mm_add_ps(b1, p.1);
            }
            if j + 2 < N {
                let p = glied(j + 2);
                a2 = _mm_add_ps(a2, p.0);
                b2 = _mm_add_ps(b2, p.1);
            }
            let s0 = _mm_add_ps(_mm_add_ps(a0, a1), _mm_add_ps(a2, a3));
            let s1 = _mm_add_ps(_mm_add_ps(b0, b1), _mm_add_ps(b2, b3));
            let betrag = _mm_castsi128_ps(_mm_set1_epi32(i32::MAX));
            let m = _mm_max_ps(_mm_and_ps(s0, betrag), _mm_and_ps(s1, betrag));
            let m = _mm_max_ps(m, _mm_movehl_ps(m, m));
            _mm_cvtss_f32(_mm_max_ss(m, _mm_shuffle_ps(m, m, 1)))
        }
    }

    /// # Safety
    /// Nur aufrufen, wenn der Rechner AVX hat.
    #[target_feature(enable = "avx")]
    pub unsafe fn f32_avx<const N: usize>(tab: &[[f32; 8]; N], h: &[f32; N]) -> f32 {
        // SAFETY: AVX sichert der Aufrufer zu. Jede Zeile hat acht Werte, alle werden gelesen.
        unsafe {
            // vier Teilsummen (Stützstelle j zählt zu j mod 4)
            let (mut a0, mut a1, mut a2, mut a3) = (_mm256_setzero_ps(), _mm256_setzero_ps(), _mm256_setzero_ps(), _mm256_setzero_ps());
            let glied = |j: usize| _mm256_mul_ps(_mm256_loadu_ps(tab[j].as_ptr()), _mm256_set1_ps(h[j]));
            let mut j = 0;
            while j + 4 <= N {
                a0 = _mm256_add_ps(a0, glied(j));
                a1 = _mm256_add_ps(a1, glied(j + 1));
                a2 = _mm256_add_ps(a2, glied(j + 2));
                a3 = _mm256_add_ps(a3, glied(j + 3));
                j += 4;
            }
            if j < N {
                a0 = _mm256_add_ps(a0, glied(j));
            }
            if j + 1 < N {
                a1 = _mm256_add_ps(a1, glied(j + 1));
            }
            if j + 2 < N {
                a2 = _mm256_add_ps(a2, glied(j + 2));
            }
            let summe = _mm256_add_ps(_mm256_add_ps(a0, a1), _mm256_add_ps(a2, a3));
            let betrag = _mm256_castsi256_ps(_mm256_set1_epi32(i32::MAX));
            let m = _mm256_and_ps(summe, betrag);
            let m = _mm_max_ps(_mm256_castps256_ps128(m), _mm256_extractf128_ps(m, 1));
            let m = _mm_max_ps(m, _mm_movehl_ps(m, m));
            _mm_cvtss_f32(_mm_max_ss(m, _mm_shuffle_ps(m, m, 1)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zufall(zustand: &mut u64) -> f64 {
        *zustand = zustand.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (*zustand >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    }

    #[test]
    fn alle_fassungen_sind_bitgleich() {
        // Tabellen und Verläufe aus Zufallszahlen, dazu sehr kleine und sehr große Werte:
        // Schleife, Grundumfang und (wenn der Rechner sie hat) AVX liefern dasselbe Bit für Bit
        let erkannt = Befehlssatz::erkennen();
        let mut z = 7u64;
        for lauf in 0..2000 {
            let skala = [1.0, 1.0e-12, 1.0e9, 0.0][lauf % 4];
            let mut tab64 = [[0.0f64; 8]; 16];
            let mut tab32 = [[0.0f32; 8]; 64];
            let mut h64 = [0.0f64; 16];
            let mut h32 = [0.0f32; 64];
            for zeile in tab64.iter_mut() {
                for w in zeile[..7].iter_mut() {
                    *w = zufall(&mut z);
                }
            }
            for zeile in tab32.iter_mut() {
                for w in zeile[..7].iter_mut() {
                    *w = zufall(&mut z) as f32;
                }
            }
            for w in h64.iter_mut() {
                *w = zufall(&mut z) * skala;
            }
            for w in h32.iter_mut() {
                *w = (zufall(&mut z) * skala) as f32;
            }
            let soll64 = allgemein_f64(&tab64, &h64);
            let soll32 = allgemein_f32(&tab32, &h32);
            for satz in [Befehlssatz::grundumfang(), erkannt] {
                assert_eq!(groesste_f64(&tab64, &h64, satz).to_bits(), soll64.to_bits(), "64 Bit, {satz:?}, Lauf {lauf}");
                assert_eq!(groesste_f32(&tab32, &h32, satz).to_bits(), soll32.to_bits(), "32 Bit, {satz:?}, Lauf {lauf}");
            }
        }
    }

    #[test]
    fn letzte_liefert_die_juengsten_zuerst() {
        let mut l = Letzte::<f64, 5>::neu();
        assert_eq!(*l.werte(), [0.0; 5]);
        for n in 1..=23 {
            l.schieben(n as f64);
            for j in 0..5 {
                let soll = if n > j { (n - j) as f64 } else { 0.0 };
                assert_eq!(l.werte()[j], soll, "nach {n} Samples, {j} zurück");
                assert_eq!(l.alt(j), soll);
            }
        }
        l.leeren();
        assert_eq!(*l.werte(), [0.0; 5]);
    }

    #[test]
    fn liefert_den_groessten_betrag_auch_bei_negativen_summen() {
        let mut tab = [[0.0f64; 8]; 12];
        tab[3][2] = -2.0;
        tab[5][6] = 0.5;
        let mut h = [0.0f64; 12];
        h[3] = 0.75;
        h[5] = 1.0;
        for satz in [Befehlssatz::grundumfang(), Befehlssatz::erkennen()] {
            assert_eq!(groesste_f64(&tab, &h, satz), 1.5);
        }
    }
}
