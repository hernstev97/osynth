//! Phasenmodi des Kanal-EQ mit Latenz (OSY-59): „Natürliche Phase“ und „Lineare Phase“.
//!
//! Beide rechnen mit einem Filterkern, der aus den Einstellungen der Bänder entsteht und über
//! [`super::faltung::Faltung`] gefaltet wird. Dieses Modul baut den Kern.
//!
//! # Lineare Phase
//! (M) Wie das Vorbild: Der Kern ist die nullphasige Impulsantwort des **Betrags** der analogen
//! Vorbilder aller Bänder, mit einem Hann-Fenster der halben Länge `H` begrenzt. `H` ist
//! 2048, 4096, 8192, 16 384 oder 65 536 Samples ([`osynth_modell::EqAufloesung`], bei 88,2 und
//! 96 kHz das Doppelte), die Latenz `H` plus ein Block von 1024 Samples. Die Bänder selbst
//! rechnen dann nicht; ein Allpass hat keinen Betrag und wirkt in diesem Modus nicht.
//!
//! # Natürliche Phase
//! (M) Das Vorbild trifft in diesem Modus Betrag **und** Phase des analogen Filters bis
//! 0,96 · halbe Abtastrate (am Original gemessen: 0,00° und 0,000 dB bis dorthin) mit 320
//! Samples Latenz. Hier rechnen die Bänder wie ohne Latenz (minimalphasig, Betrag schon wie
//! das Vorbild), und der Kern ist die **Korrektur** `C = H_analog / H_digital`: fast nur Phase,
//! nur nahe der halben Abtastrate von 1 verschieden und deshalb kurz (halbe Länge 256, Block
//! 64, zusammen 320 Samples). Zwischen 0,96 und 1,0 · halbe Abtastrate läuft die Korrektur
//! weich auf 1 aus (ein reelles Filter hat dort die Phase 0), wie beim Vorbild.
//! (A) Die Korrektur klammert Stellen aus, an denen das Vorbild unter −160 dB liegt, und ist
//! auf ±18 dB begrenzt.
//!
//! # Kanalwege
//! Ein Band wirkt auf beide Kanäle, nur links, nur rechts, auf Mitte oder Seite. Je Frequenz
//! entsteht daraus eine 2×2-Matrix (Produkt über die Bänder in der Reihenfolge ihrer Plätze),
//! also bis zu vier Kerne; ohne Mitte/Seite zwei, mit lauter Stereo-Bändern einer.
//!
//! # Kernbau in Scheiben
//! Ein Kern kostet bis zu einigen Millisekunden Rechenzeit (Betrag an bis zu 65 537
//! Frequenzen, eine Rück-FFT, je Kernteil eine FFT). Der Bau läuft deshalb im Takt des EQ in
//! kleinen Scheiben ([`BUDGET`] Arbeitseinheiten je Takt), immer an denselben Stellen im
//! Signal: Das Ergebnis hängt nicht von der Blockgröße ab, und Wiedergabe und Export sind
//! gleich. Ändert sich eine Einstellung (auch der Versatz eines dynamischen Bands), beginnt
//! nach dem laufenden Bau der nächste; die Faltung blendet vom alten auf den neuen Kern.
//! Im Modus „Natürliche Phase“ dauert ein Bau wenige Millisekunden, bei „Lineare Phase“ je nach
//! Auflösung rund 50 ms (Mittel) bis 0,5 s (Maximal).
//!
//! # Naht für dynamische Bänder
//! Der Kern entsteht aus dem **wirksamen** Gain jedes Bands, wie [`super::band::Band`] ihn
//! zuletzt entworfen hat (eingestellter Gain plus Versatz der Dynamik, mal Skalierung;
//! [`super::band::Band::bild`]). Der Versatz eines dynamischen Bands kommt so in jedem Modus
//! an: ohne Latenz und in „Natürliche Phase“ sofort über die Filter der Bänder, in „Lineare
//! Phase“ mit der Dauer eines Kernbaus und der Überblendung.
use super::band::Band;
use super::faltung::{Faltung, Fft, FftLauf, KernArt};
use crate::bausteine::filter::{Analog, Art, MAX_TEILE, Satz, Vorgabe};
use osynth_modell::{EQ_BAENDER, EQ_LINEAR_BLOCK, EqAufloesung, EqKanal, eq_raten_faktor};
use std::f64::consts::PI;

/// Arbeitseinheiten je Takt (16 Samples) für den Kernbau; eine Einheit ist etwa ein
/// FFT-Schmetterling (wenige Nanosekunden).
pub const BUDGET: i64 = 4096;
/// Natürliche Phase: Blocklänge der Faltung
pub const NATUERLICH_BLOCK: usize = 64;
/// Natürliche Phase: halbe Länge des Korrekturkerns
pub const NATUERLICH_HALB: usize = 256;
/// Natürliche Phase: bis zu diesem Anteil der halben Abtastrate gilt die volle Korrektur (M)
pub const NATUERLICH_BIS: f64 = 0.96;
/// Lineare Phase: Überblendung beim Kernwechsel in Blöcken
const LINEAR_BLENDE: usize = 1;
/// Natürliche Phase: Überblendung beim Kernwechsel in Blöcken (256 Samples)
const NATUERLICH_BLENDE: usize = 4;

/// Was der Kernbau von einem Band festhält.
#[derive(Clone, Copy)]
struct Bild {
    kanal: EqKanal,
    /// Bandfrequenz in Hz
    f0: f64,
    n: usize,
    umgekehrt: bool,
    teile: [Analog; MAX_TEILE],
    /// die digitalen Abschnitte, mit denen das Band rechnet (nur Natürliche Phase)
    satz: Satz,
}

const ANALOG_LEER: Analog = Analog { ordnung: 2, zaehler: [1.0, 1.0, 1.0], nenner: [1.0, 1.0], nullen_dc: 0, kerbe: false, allpass: false, bilinear: false };

impl Bild {
    const LEER: Bild = Bild { kanal: EqKanal::Stereo, f0: 1000.0, n: 0, umgekehrt: false, teile: [ANALOG_LEER; MAX_TEILE], satz: Satz::DURCHLASS };

    fn neu(v: &Vorgabe, kanal: EqKanal, satz: &Satz) -> Bild {
        let mut teile = [ANALOG_LEER; MAX_TEILE];
        let (n, umgekehrt) = v.analog(false, &mut teile);
        Bild { kanal, f0: if v.frequenz.is_finite() { v.frequenz.clamp(0.1, 1.0e6) } else { 1000.0 }, n, umgekehrt, teile, satz: *satz }
    }

    /// Betrag des analogen Vorbilds bei `f` Hz.
    #[inline]
    fn betrag(&self, f: f64) -> f64 {
        let u = f / self.f0;
        let mut b2 = 1.0;
        for a in &self.teile[..self.n] {
            b2 *= a.betrag2(u);
        }
        let b = b2.sqrt();
        if self.umgekehrt {
            if b > 1e-150 { 1.0 / b } else { 1.0 }
        } else {
            b
        }
    }

    /// Analoges Vorbild `a` und Kehrwert der digitalen Abschnitte `1/d` des Bands bei `f` Hz,
    /// beide hoch `g` (0 … 1): `tan` = tan(ω/2); `gewicht` lässt die Korrektur zur halben
    /// Abtastrate hin auslaufen. Ihr Produkt ist die Korrektur `(H_analog / H_digital)^g`.
    #[inline]
    fn paar(&self, f: f64, tan: f64, gewicht: f64) -> ((f64, f64), (f64, f64)) {
        const EINS: ((f64, f64), (f64, f64)) = ((1.0, 0.0), (1.0, 0.0));
        let u = f / self.f0;
        let (mut ar, mut ai) = (1.0, 0.0);
        for a in &self.teile[..self.n] {
            let h = a.antwort(u);
            (ar, ai) = (ar * h.re - ai * h.im, ar * h.im + ai * h.re);
        }
        if self.umgekehrt {
            let a2 = ar * ar + ai * ai;
            if !(a2 > 1e-300) {
                return EINS;
            }
            (ar, ai) = (ar / a2, -ai / a2);
        }
        let (mut dr, mut di) = (1.0, 0.0);
        for t in self.satz.teile() {
            let h = t.haupt.antwort_tan(tan);
            (dr, di) = (dr * h.re - di * h.im, dr * h.im + di * h.re);
            if let Some(k) = &t.korrektur {
                let h = k.antwort_tan(tan);
                (dr, di) = (dr * h.re - di * h.im, dr * h.im + di * h.re);
            }
        }
        let a2 = ar * ar + ai * ai;
        let d2 = dr * dr + di * di;
        // (A) wo das Vorbild unter −160 dB liegt (tief im Sperrbereich, in einer Kerbe), gibt es
        // nichts zu korrigieren; bis −120 dB setzt die Korrektur weich ein
        if !(a2 > 1e-16 && d2 > 1e-300 && a2.is_finite() && d2.is_finite()) {
            return EINS;
        }
        let g = gewicht * ((a2 * 1e16).log10() / 4.0).clamp(0.0, 1.0);
        // (A) Korrektur auf ±18 dB begrenzt
        let c2 = a2 / d2;
        if g >= 1.0 && c2 < 63.0 && c2 > 1.0 / 63.0 {
            return ((ar, ai), (dr / d2, -di / d2));
        }
        // als Betrag (in Neper) und Winkel ausblenden und begrenzen
        let neper = (0.5 * c2.ln()).clamp(-2.07, 2.07) - 0.5 * c2.ln();
        let hoch = |re: f64, im: f64, vz: f64, dazu: f64| {
            let (n, w) = ((vz * 0.5 * (re * re + im * im).ln() + dazu) * g, vz * im.atan2(re) * g);
            let b = n.exp();
            (b * w.cos(), b * w.sin())
        };
        (hoch(ar, ai, 1.0, neper), hoch(dr, di, -1.0, 0.0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Zustand {
    Ruhe,
    /// Matrix je Frequenz, ab dieser Frequenzstelle
    Stellen(usize),
    /// Rück-FFT des Kerns `.0` vorbereiten
    Zeit(usize),
    /// Rück-FFT des Kerns läuft
    ZeitFft(usize),
    /// Kernteil `.1` des Kerns `.0` ausschneiden
    Teil(usize, usize),
    /// FFT des Kernteils läuft
    TeilFft(usize, usize),
}

/// Kernbau und Faltung eines Phasenmodus.
pub struct Phase {
    natuerlich: bool,
    abtastrate: f64,
    /// Länge der Rück-FFT des Kernbaus
    n: usize,
    /// halbe Kernlänge
    halb: usize,
    pub faltung: Faltung,
    fft: Fft,
    fft_teil: Fft,
    bilder: [Bild; EQ_BAENDER],
    belegt: [bool; EQ_BAENDER],
    art: KernArt,
    spek_re: [Box<[f64]>; 4],
    spek_im: [Box<[f64]>; 4],
    zeit_re: Box<[f64]>,
    zeit_im: Box<[f64]>,
    teil_re: Box<[f64]>,
    teil_im: Box<[f64]>,
    /// tan(ω/2) je Frequenzstelle (nur Natürliche Phase)
    tan: Box<[f64]>,
    zustand: Zustand,
    lauf: FftLauf,
    /// Stand der Einstellungen, für den der Kern im Bau ist bzw. zuletzt gebaut wurde
    stand_bau: u64,
    stand_fertig: Option<u64>,
    /// Zahl der fertig gebauten Kerne (für Tests und Messungen)
    pub gebaut: u64,
}

impl Phase {
    /// Lineare Phase mit der Auflösung `aufloesung`.
    pub fn linear(abtastrate: f64, aufloesung: EqAufloesung) -> Phase {
        let rf = eq_raten_faktor(abtastrate);
        let halb = aufloesung.halbe_laenge() * rf;
        let block = EQ_LINEAR_BLOCK * rf;
        // (M) Der Betrag wird an genau so vielen Frequenzen abgetastet, wie der Kern Abgriffe hat
        // (Rück-FFT der Länge 2·H), dann gefenstert. So rechnet das Vorbild: Mit dieser Länge
        // deckt sich die Kurve tiefer, schmaler Filter in jeder Auflösung auf 0,000 dB mit der
        // Messung; mit einer längeren Rück-FFT (weniger Rückfaltung der Impulsantwort, an sich
        // genauer) liegt eine Glocke bei 100 Hz in der niedrigsten Auflösung 0,12 dB daneben.
        let n = 2 * halb;
        Phase::neu(false, abtastrate, n, halb, block, LINEAR_BLENDE)
    }

    /// Natürliche Phase.
    pub fn natuerlich(abtastrate: f64) -> Phase {
        Phase::neu(true, abtastrate, 4 * NATUERLICH_HALB, NATUERLICH_HALB, NATUERLICH_BLOCK, NATUERLICH_BLENDE)
    }

    fn neu(natuerlich: bool, abtastrate: f64, n: usize, halb: usize, block: usize, blende: usize) -> Phase {
        let feld = |n: usize| vec![0.0f64; n].into_boxed_slice();
        let stellen = n / 2 + 1;
        let tan = if natuerlich { (0..stellen).map(|k| (PI * k as f64 / n as f64).tan().min(1e300)).collect() } else { feld(0) };
        Phase {
            natuerlich,
            abtastrate,
            n,
            halb,
            faltung: Faltung::neu(block, 2 * halb / block, halb, blende),
            fft: Fft::neu(n),
            fft_teil: Fft::neu(2 * block),
            bilder: [Bild::LEER; EQ_BAENDER],
            belegt: [false; EQ_BAENDER],
            art: KernArt::Einheit,
            spek_re: [feld(stellen), feld(stellen), feld(stellen), feld(stellen)],
            spek_im: [feld(stellen), feld(stellen), feld(stellen), feld(stellen)],
            zeit_re: feld(n),
            zeit_im: feld(n),
            teil_re: feld(2 * block),
            teil_im: feld(2 * block),
            tan,
            zustand: Zustand::Ruhe,
            lauf: FftLauf::default(),
            stand_bau: 0,
            stand_fertig: None,
            gebaut: 0,
        }
    }

    /// Latenz in Samples.
    pub fn latenz(&self) -> usize {
        self.faltung.latenz()
    }

    /// Läuft gerade ein Kernbau, oder wartet ein fertiger Kern auf den Tausch?
    pub fn baut(&self) -> bool {
        self.zustand != Zustand::Ruhe || !self.faltung.frei()
    }

    /// Einstellungen der Bänder festhalten und den Bau beginnen.
    fn beginnen(&mut self, baender: &[Band], stand: u64) {
        let (mut seite, mut einzeln, mut irgendeins) = (false, false, false);
        for (i, b) in baender.iter().enumerate().take(EQ_BAENDER) {
            self.belegt[i] = false;
            let Some((v, kanal)) = b.bild() else { continue };
            // In der linearen Phase zählt nur der Betrag: Ein Allpass wirkt nicht.
            if !self.natuerlich && v.art == Art::Allpass {
                continue;
            }
            let bild = Bild::neu(&v, kanal, b.satz());
            if bild.n == 0 {
                continue;
            }
            self.bilder[i] = bild;
            self.belegt[i] = true;
            irgendeins = true;
            match kanal {
                EqKanal::Mitte | EqKanal::Seite => seite = true,
                EqKanal::Links | EqKanal::Rechts => einzeln = true,
                EqKanal::Stereo => {}
            }
        }
        self.art = if !irgendeins {
            KernArt::Einheit
        } else if seite {
            KernArt::Voll
        } else if einzeln {
            KernArt::Diagonal
        } else {
            KernArt::Gleich
        };
        self.stand_bau = stand;
        self.zustand = if irgendeins { Zustand::Stellen(0) } else { Zustand::Zeit(0) };
    }

    /// Matrix der Bänder an der Frequenzstelle `k`.
    #[inline]
    fn stelle(&mut self, k: usize) {
        let f = k as f64 * self.abtastrate / self.n as f64;
        let ny = 0.5 * self.abtastrate;
        // m[zeile][spalte]: Zeile = Ausgang (links, rechts), Spalte = Eingang
        let mut m = [[(1.0f64, 0.0f64), (0.0, 0.0)], [(0.0, 0.0), (1.0, 0.0)]];
        let mal = |a: (f64, f64), b: (f64, f64)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
        let gewicht = if self.natuerlich {
            let x = ((f / ny - NATUERLICH_BIS) / (1.0 - NATUERLICH_BIS)).clamp(0.0, 1.0);
            0.5 * (1.0 + (PI * x).cos())
        } else {
            1.0
        };
        // Band von links an die Matrix: M ← M_Band(c) · M
        let links = |m: &mut [[(f64, f64); 2]; 2], kanal: EqKanal, c: (f64, f64)| match kanal {
            EqKanal::Stereo => {
                for z in m.iter_mut() {
                    z[0] = mal(z[0], c);
                    z[1] = mal(z[1], c);
                }
            }
            EqKanal::Links => m[0] = [mal(m[0][0], c), mal(m[0][1], c)],
            EqKanal::Rechts => m[1] = [mal(m[1][0], c), mal(m[1][1], c)],
            EqKanal::Mitte | EqKanal::Seite => {
                // I + (c − 1)/2 · [[1, ±1], [±1, 1]]
                let vz = if kanal == EqKanal::Mitte { 1.0 } else { -1.0 };
                let h = (0.5 * (c.0 - 1.0), 0.5 * c.1);
                for s in 0..2 {
                    let d = mal(h, (m[0][s].0 + vz * m[1][s].0, m[0][s].1 + vz * m[1][s].1));
                    m[0][s] = (m[0][s].0 + d.0, m[0][s].1 + d.1);
                    m[1][s] = (m[1][s].0 + vz * d.0, m[1][s].1 + vz * d.1);
                }
            }
        };
        // Band von rechts an die Matrix: M ← M · M_Band(c)
        let rechts = |m: &mut [[(f64, f64); 2]; 2], kanal: EqKanal, c: (f64, f64)| match kanal {
            EqKanal::Stereo => {
                for z in m.iter_mut() {
                    z[0] = mal(z[0], c);
                    z[1] = mal(z[1], c);
                }
            }
            EqKanal::Links => (m[0][0], m[1][0]) = (mal(m[0][0], c), mal(m[1][0], c)),
            EqKanal::Rechts => (m[0][1], m[1][1]) = (mal(m[0][1], c), mal(m[1][1], c)),
            EqKanal::Mitte | EqKanal::Seite => {
                let vz = if kanal == EqKanal::Mitte { 1.0 } else { -1.0 };
                let h = (0.5 * (c.0 - 1.0), 0.5 * c.1);
                for z in m.iter_mut() {
                    let d = mal(h, (z[0].0 + vz * z[1].0, z[0].1 + vz * z[1].1));
                    z[0] = (z[0].0 + d.0, z[0].1 + d.1);
                    z[1] = (z[1].0 + vz * d.0, z[1].1 + vz * d.1);
                }
            }
        };
        if self.natuerlich && self.art != KernArt::Gleich {
            // Kanalwege gemischt: Die Matrizen der Bänder vertauschen nicht. Korrektur genau:
            // C = A_n ⋯ A_1 · D_1⁻¹ ⋯ D_n⁻¹ (A analog, D digital, in der Reihenfolge der Plätze).
            for i in 0..EQ_BAENDER {
                if self.belegt[i] {
                    let b = &self.bilder[i];
                    links(&mut m, b.kanal, b.paar(f, self.tan[k], gewicht).0);
                }
            }
            for i in 0..EQ_BAENDER {
                if self.belegt[i] {
                    let b = &self.bilder[i];
                    rechts(&mut m, b.kanal, b.paar(f, self.tan[k], gewicht).1);
                }
            }
        } else {
            for i in 0..EQ_BAENDER {
                if !self.belegt[i] {
                    continue;
                }
                let b = &self.bilder[i];
                let c = if self.natuerlich {
                    let (a, d) = b.paar(f, self.tan[k], gewicht);
                    mal(a, d)
                } else {
                    (b.betrag(f), 0.0)
                };
                links(&mut m, b.kanal, c);
            }
        }
        for (e, w) in [m[0][0], m[1][1], m[0][1], m[1][0]].into_iter().enumerate() {
            self.spek_re[e][k] = w.0;
            self.spek_im[e][k] = w.1;
        }
    }

    /// Ein Stück des Kernbaus rechnen, höchstens `budget` Arbeitseinheiten. `true`, wenn der
    /// Kern fertig im Bau-Satz der Faltung liegt.
    fn schritt(&mut self, budget: &mut i64) -> bool {
        let stellen = self.n / 2 + 1;
        let (p, k) = (self.faltung.block(), self.faltung.teile());
        loop {
            match self.zustand {
                Zustand::Ruhe => return false,
                Zustand::Stellen(von) => {
                    let baender = self.belegt.iter().filter(|b| **b).count() as i64;
                    let kosten = 4 + baender * if !self.natuerlich { 8 } else if self.art == KernArt::Gleich { 24 } else { 48 };
                    let bis = (von as i64 + ((*budget).max(kosten) / kosten)).min(stellen as i64) as usize;
                    for s in von..bis {
                        self.stelle(s);
                    }
                    *budget -= (bis - von) as i64 * kosten;
                    self.zustand = if bis == stellen { Zustand::Zeit(0) } else { Zustand::Stellen(bis) };
                }
                Zustand::Zeit(e) => {
                    if e >= self.art.kerne() {
                        self.faltung.bau().art = self.art;
                        self.zustand = Zustand::Ruhe;
                        return true;
                    }
                    // hermitesch ergänzen: die Impulsantwort ist reell
                    let (n, h) = (self.n, self.n / 2);
                    self.zeit_re[..=h].copy_from_slice(&self.spek_re[e]);
                    self.zeit_im[..=h].copy_from_slice(&self.spek_im[e]);
                    self.zeit_im[0] = 0.0;
                    self.zeit_im[h] = 0.0;
                    for i in 1..h {
                        self.zeit_re[n - i] = self.spek_re[e][i];
                        self.zeit_im[n - i] = -self.spek_im[e][i];
                    }
                    *budget -= (n / 2) as i64;
                    self.lauf = FftLauf::default();
                    self.zustand = Zustand::ZeitFft(e);
                }
                Zustand::ZeitFft(e) => {
                    if self.fft.weiter(&mut self.lauf, &mut self.zeit_re, &mut self.zeit_im, true, budget) {
                        self.zustand = Zustand::Teil(e, 0);
                    }
                }
                Zustand::Teil(e, t) => {
                    if t >= k {
                        self.zustand = Zustand::Zeit(e + 1);
                        continue;
                    }
                    // Abgriff j des Kerns liegt bei der Zeit j − halb; Hann-Fenster der halben Länge `halb`
                    let (n, halb) = (self.n, self.halb);
                    for j in 0..p {
                        let abgriff = t * p + j;
                        let zeit = abgriff as isize - halb as isize;
                        let fenster = 0.5 * (1.0 + (PI * zeit as f64 / halb as f64).cos());
                        self.teil_re[j] = self.zeit_re[zeit.rem_euclid(n as isize) as usize] * fenster;
                    }
                    self.teil_re[p..].fill(0.0);
                    self.teil_im.fill(0.0);
                    *budget -= p as i64;
                    self.lauf = FftLauf::default();
                    self.zustand = Zustand::TeilFft(e, t);
                }
                Zustand::TeilFft(e, t) => {
                    if self.fft_teil.weiter(&mut self.lauf, &mut self.teil_re, &mut self.teil_im, false, budget) {
                        let bins = p + 1;
                        let satz = self.faltung.bau();
                        satz.re[e][t * bins..(t + 1) * bins].copy_from_slice(&self.teil_re[..bins]);
                        satz.im[e][t * bins..(t + 1) * bins].copy_from_slice(&self.teil_im[..bins]);
                        self.zustand = Zustand::Teil(e, t + 1);
                    }
                }
            }
            if *budget <= 0 {
                return false;
            }
        }
    }

    /// Im Takt des EQ: Kernbau fortsetzen oder, wenn sich `stand` (Zähler aller Änderungen an
    /// den Bändern) seit dem letzten Kern geändert hat, einen neuen beginnen.
    pub fn takt(&mut self, baender: &[Band], stand: u64) {
        if self.zustand == Zustand::Ruhe {
            if self.stand_fertig == Some(stand) || !self.faltung.frei() {
                return;
            }
            self.beginnen(baender, stand);
        }
        let mut budget = BUDGET;
        if self.schritt(&mut budget) {
            self.faltung.uebernehmen();
            self.stand_fertig = Some(self.stand_bau);
            self.gebaut += 1;
        }
    }

    /// Kern sofort und ganz bauen und ohne Überblendung einsetzen (außerhalb des Audio-Threads,
    /// vor dem ersten Block).
    pub fn einrasten(&mut self, baender: &[Band], stand: u64) {
        self.zustand = Zustand::Ruhe;
        self.faltung.zuruecksetzen();
        if !self.faltung.frei() {
            // ein fertiger Kern wartete noch auf den Tausch: er wird überschrieben
            self.faltung.sofort_uebernehmen();
        }
        self.beginnen(baender, stand);
        let mut budget = i64::MAX;
        let fertig = self.schritt(&mut budget);
        debug_assert!(fertig);
        self.faltung.sofort_uebernehmen();
        self.stand_fertig = Some(stand);
        self.gebaut += 1;
    }

    pub fn zuruecksetzen(&mut self) {
        self.faltung.zuruecksetzen();
    }
}
