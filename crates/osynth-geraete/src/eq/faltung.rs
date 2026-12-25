//! Faltung mit langem Filterkern für die Phasenmodi des Kanal-EQ (OSY-59): gleichmäßig
//! unterteilte Faltung im Frequenzbereich („overlap-save“), Stereo mit bis zu vier Kernen
//! (links→links, rechts→rechts und die beiden Kreuzwege für Mitte/Seite), Überblendung vom
//! alten auf einen neuen Kern, dazu die FFT, die sie braucht.
//!
//! # Aufbau
//! Der Kern hat `K·P` Abgriffe (`P` Blocklänge, `K` Teile) und liegt als `K` Spektren der Länge
//! `P + 1` vor. Je Block von `P` Samples: eine FFT der letzten `2·P` Eingangssamples je Kanal,
//! `K` Produkte Spektrum mal Kernteil, eine Rück-FFT je Kanal. Die Produkte mit den älteren
//! Eingangsspektren (alle außer dem neuesten) stehen schon zu Blockbeginn fest; sie werden über
//! den Block verteilt gerechnet ([`Faltung::rechnen`] arbeitet anteilig vor), damit die Last
//! nicht in einem Sample anfällt.
//!
//! # Latenz
//! Genau `P` Samples (ein Block) plus die Lage der Kernmitte, die der Kern selbst mitbringt.
//!
//! # Kernwechsel
//! Es gibt zwei Kernsätze: den, der rechnet, und einen, den der Kernbau
//! ([`super::phase`]) füllt. [`Faltung::uebernehmen`] meldet ihn fertig; an der nächsten
//! Blockgrenze tauschen die beiden, und über [`Faltung::blende_bloecke`] Blöcke rechnen alter
//! und neuer Kern nebeneinander und werden weich überblendet ([`super::band::gewicht`]). Kein
//! Knacken, keine Lücke.
//!
//! # Echtzeit
//! Alles wird beim Anlegen reserviert. Danach keine Speicherreservierung, keine Sperre.
use super::band::gewicht;
use std::f64::consts::PI;

/// FFT der Länge `n` (Zweierpotenz), Real- und Imaginärteil in getrennten Feldern. Lässt sich
/// in Scheiben rechnen ([`Fft::weiter`]), damit ein langer Kernbau den Audio-Thread nie lange
/// hält.
pub struct Fft {
    n: usize,
    stufen: u32,
    cos: Box<[f64]>,
    sin: Box<[f64]>,
    rev: Box<[u32]>,
}

/// Stand einer FFT, die in Scheiben gerechnet wird.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FftLauf {
    /// 0 = Umordnen, 1 … = Stufe
    phase: u32,
    pos: usize,
}

impl Fft {
    pub fn neu(n: usize) -> Fft {
        assert!(n.is_power_of_two() && n >= 2);
        let stufen = n.trailing_zeros();
        let cos = (0..n / 2).map(|i| (2.0 * PI * i as f64 / n as f64).cos()).collect();
        let sin = (0..n / 2).map(|i| (2.0 * PI * i as f64 / n as f64).sin()).collect();
        let rev = (0..n as u32).map(|i| i.reverse_bits() >> (32 - stufen)).collect();
        Fft { n, stufen, cos, sin, rev }
    }

    pub fn n(&self) -> usize {
        self.n
    }

    /// Arbeitseinheiten einer ganzen Transformation (für das Budget von [`Fft::weiter`]).
    pub fn aufwand(&self) -> usize {
        self.n + self.n / 2 * self.stufen as usize
    }

    /// Ganze Transformation an Ort und Stelle. `invers`: Rücktransformation mit `1/n`.
    pub fn rechne(&self, re: &mut [f64], im: &mut [f64], invers: bool) {
        let mut lauf = FftLauf::default();
        let mut budget = i64::MAX;
        self.weiter(&mut lauf, re, im, invers, &mut budget);
    }

    /// Ein Stück der Transformation rechnen, höchstens `budget` Arbeitseinheiten (wird
    /// heruntergezählt). `true`, wenn sie fertig ist. Mit `FftLauf::default()` beginnen.
    pub fn weiter(&self, lauf: &mut FftLauf, re: &mut [f64], im: &mut [f64], invers: bool, budget: &mut i64) -> bool {
        let n = self.n;
        let (re, im) = (&mut re[..n], &mut im[..n]);
        if lauf.phase == 0 {
            let bis = (lauf.pos as i64 + (*budget).max(1)).min(n as i64) as usize;
            for i in lauf.pos..bis {
                let j = self.rev[i] as usize;
                if i < j {
                    re.swap(i, j);
                    im.swap(i, j);
                }
            }
            *budget -= (bis - lauf.pos) as i64;
            lauf.pos = bis;
            if bis < n {
                return false;
            }
            *lauf = FftLauf { phase: 1, pos: 0 };
        }
        let vz = if invers { 1.0 } else { -1.0 };
        while lauf.phase <= self.stufen {
            if *budget <= 0 {
                return false;
            }
            let m = 1usize << (lauf.phase - 1);
            let schritt = n / (2 * m);
            // Schmetterlinge dieser Stufe: Index b = Gruppe · m + k
            let bis = (lauf.pos as i64 + *budget).min((n / 2) as i64) as usize;
            let mut b = lauf.pos;
            while b < bis {
                let (gruppe, k0) = (b / m, b % m);
                let k1 = m.min(k0 + (bis - b));
                let start = gruppe * 2 * m;
                for k in k0..k1 {
                    let (c, s) = (self.cos[k * schritt], vz * self.sin[k * schritt]);
                    let (i, j) = (start + k, start + k + m);
                    let tr = re[j] * c - im[j] * s;
                    let ti = re[j] * s + im[j] * c;
                    re[j] = re[i] - tr;
                    im[j] = im[i] - ti;
                    re[i] += tr;
                    im[i] += ti;
                }
                b += k1 - k0;
            }
            *budget -= (bis - lauf.pos) as i64;
            lauf.pos = bis;
            if bis < n / 2 {
                return false;
            }
            *lauf = FftLauf { phase: lauf.phase + 1, pos: 0 };
        }
        if invers {
            let f = 1.0 / n as f64;
            for v in re.iter_mut().chain(im.iter_mut()) {
                *v *= f;
            }
        }
        true
    }
}

/// Welche Kerne ein Satz hat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KernArt {
    /// kein Kern: reine Verzögerung um die Kernmitte, Bit für Bit
    Einheit,
    /// ein Kern für beide Kanäle
    Gleich,
    /// je ein Kern für links und rechts
    Diagonal,
    /// vier Kerne: links→links, rechts→rechts, rechts→links, links→rechts
    Voll,
}

impl KernArt {
    /// Zahl der belegten Kerne.
    pub fn kerne(self) -> usize {
        match self {
            KernArt::Einheit => 0,
            KernArt::Gleich => 1,
            KernArt::Diagonal => 2,
            KernArt::Voll => 4,
        }
    }
}

/// Ein Satz Kerne im Frequenzbereich: je Kern `K` Teile mit `P + 1` Werten.
pub struct KernSatz {
    pub art: KernArt,
    pub re: [Box<[f64]>; 4],
    pub im: [Box<[f64]>; 4],
}

impl KernSatz {
    fn neu(laenge: usize) -> KernSatz {
        let feld = || vec![0.0f64; laenge].into_boxed_slice();
        KernSatz { art: KernArt::Einheit, re: [feld(), feld(), feld(), feld()], im: [feld(), feld(), feld(), feld()] }
    }
}

/// Die Faltung. Siehe die Doku des Moduls.
pub struct Faltung {
    p: usize,
    k: usize,
    /// Lage der Kernmitte in Abgriffen (Verzögerung, die der Kern mitbringt)
    mitte: usize,
    fft: Fft,
    saetze: [KernSatz; 2],
    /// Index des Satzes, der rechnet (der andere ist der alte bzw. der im Bau)
    aktiv: usize,
    /// der Satz im Bau ist fertig und wartet auf die nächste Blockgrenze
    bereit: bool,
    blende_bloecke: usize,
    /// Blöcke, die noch mit beiden Sätzen gerechnet werden
    blende_rest: usize,
    /// der Block, der gerade ausgegeben wird, ist überblendet; sein Platz in der Blende
    lese_blende: Option<usize>,
    ein: [Box<[f64]>; 2],
    pos: usize,
    fdl_re: [Box<[f64]>; 2],
    fdl_im: [Box<[f64]>; 2],
    /// Platz des neuesten Eingangsspektrums
    fdl_pos: usize,
    /// Summen der Produkte je Satz (0 = aktiv, 1 = alt) und Kanal
    acc_re: [[Box<[f64]>; 2]; 2],
    acc_im: [[Box<[f64]>; 2]; 2],
    /// nächster Kernteil, dessen Produkt noch fehlt (1 … K)
    teil_naechst: usize,
    /// Ausgang je Satz (0 = aktiv, 1 = alt) und Kanal
    aus: [[Box<[f64]>; 2]; 2],
    /// Eingang der letzten `mitte + 2·P` Samples (für den Satz ohne Kern)
    roh: [Box<[f64]>; 2],
    roh_pos: usize,
    arbeit_re: Box<[f64]>,
    arbeit_im: Box<[f64]>,
}

impl Faltung {
    /// `p`: Blocklänge (Zweierpotenz), `k`: Zahl der Kernteile, `mitte`: Lage der Kernmitte,
    /// `blende_bloecke`: Dauer der Überblendung beim Kernwechsel in Blöcken.
    pub fn neu(p: usize, k: usize, mitte: usize, blende_bloecke: usize) -> Faltung {
        assert!(p.is_power_of_two() && k >= 1 && mitte <= k * p && blende_bloecke >= 1);
        let feld = |n: usize| vec![0.0f64; n].into_boxed_slice();
        let bins = p + 1;
        Faltung {
            p,
            k,
            mitte,
            fft: Fft::neu(2 * p),
            saetze: [KernSatz::neu(k * bins), KernSatz::neu(k * bins)],
            aktiv: 0,
            bereit: false,
            blende_bloecke,
            blende_rest: 0,
            lese_blende: None,
            ein: [feld(2 * p), feld(2 * p)],
            pos: 0,
            fdl_re: [feld(k * bins), feld(k * bins)],
            fdl_im: [feld(k * bins), feld(k * bins)],
            fdl_pos: 0,
            acc_re: [[feld(bins), feld(bins)], [feld(bins), feld(bins)]],
            acc_im: [[feld(bins), feld(bins)], [feld(bins), feld(bins)]],
            teil_naechst: 1,
            aus: [[feld(p), feld(p)], [feld(p), feld(p)]],
            roh: [feld(mitte + 2 * p), feld(mitte + 2 * p)],
            roh_pos: 0,
            arbeit_re: feld(2 * p),
            arbeit_im: feld(2 * p),
        }
    }

    /// Blocklänge `P`
    pub fn block(&self) -> usize {
        self.p
    }

    /// Zahl der Kernteile `K`
    pub fn teile(&self) -> usize {
        self.k
    }

    /// Gesamtlänge des Kerns `K·P`.
    pub fn kern_laenge(&self) -> usize {
        self.k * self.p
    }

    /// Latenz in Samples: ein Block plus die Kernmitte.
    pub fn latenz(&self) -> usize {
        self.p + self.mitte
    }

    /// Dauer der Überblendung beim Kernwechsel in Blöcken.
    pub fn blende_bloecke(&self) -> usize {
        self.blende_bloecke
    }

    /// Art des Kernsatzes, der rechnet.
    pub fn art(&self) -> KernArt {
        self.saetze[self.aktiv].art
    }

    /// Der Satz im Bau. Nur füllen, solange [`Faltung::frei`] gilt.
    pub fn bau(&mut self) -> &mut KernSatz {
        &mut self.saetze[1 - self.aktiv]
    }

    /// Darf der Satz im Bau gefüllt werden (er wartet nicht auf den Tausch und blendet nicht
    /// mehr aus)?
    pub fn frei(&self) -> bool {
        !self.bereit && self.blende_rest == 0 && self.lese_blende.is_none()
    }

    /// Der Satz im Bau ist fertig: an der nächsten Blockgrenze tauschen und überblenden.
    pub fn uebernehmen(&mut self) {
        self.bereit = true;
    }

    /// Der Satz im Bau gilt sofort, ohne Überblendung (vor dem ersten Block).
    pub fn sofort_uebernehmen(&mut self) {
        self.aktiv = 1 - self.aktiv;
        self.bereit = false;
        self.blende_rest = 0;
        self.lese_blende = None;
    }

    /// Zustand löschen (Eingang, Ausgang, Zwischenstände); die Kerne bleiben. Eine laufende
    /// Überblendung endet sofort beim neuen Kern.
    pub fn zuruecksetzen(&mut self) {
        for kanal in 0..2 {
            self.ein[kanal].fill(0.0);
            self.fdl_re[kanal].fill(0.0);
            self.fdl_im[kanal].fill(0.0);
            self.roh[kanal].fill(0.0);
            for satz in 0..2 {
                self.acc_re[satz][kanal].fill(0.0);
                self.acc_im[satz][kanal].fill(0.0);
                self.aus[satz][kanal].fill(0.0);
            }
        }
        self.pos = 0;
        self.roh_pos = 0;
        self.fdl_pos = 0;
        self.teil_naechst = 1;
        self.blende_rest = 0;
        self.lese_blende = None;
    }

    /// Alle Signal- und Spektralpuffer leeren, aber Block-/Ringzeiger bewahren (für Stille-Schnellpfad).
    pub fn leise_leeren(&mut self) {
        for kanal in 0..2 {
            self.ein[kanal].fill(0.0);
            self.fdl_re[kanal].fill(0.0);
            self.fdl_im[kanal].fill(0.0);
            self.roh[kanal].fill(0.0);
            for satz in 0..2 {
                self.acc_re[satz][kanal].fill(0.0);
                self.acc_im[satz][kanal].fill(0.0);
                self.aus[satz][kanal].fill(0.0);
            }
        }
        self.teil_naechst = 1;
    }

    /// O(1)-Fortschritt über `n` stille Samples bei leeren Puffern und ruhigem Kernsatz (`self.frei()`).
    #[inline]
    pub fn vorruecken_stille(&mut self, n: usize) {
        if n == 0 {
            return;
        }
        let p = self.p;
        let len = self.roh[0].len();
        self.roh_pos = (self.roh_pos + n) % len;
        let gesamt = self.pos + n;
        let bloecke = gesamt / p;
        self.pos = gesamt % p;
        if bloecke > 0 {
            self.fdl_pos = (self.fdl_pos + bloecke) % self.k;
            self.teil_naechst = 1;
        }
    }

    /// Produkt des Kernteils `teil` mit dem Eingangsspektrum auf Platz `platz` zur Summe `ziel`
    /// (0 = aktiver Satz, 1 = alter Satz) addieren.
    fn addieren(&mut self, ziel: usize, teil: usize, platz: usize) {
        let satz = &self.saetze[if ziel == 0 { self.aktiv } else { 1 - self.aktiv }];
        let bins = self.p + 1;
        let (k0, x0) = (teil * bins, platz * bins);
        #[inline(always)]
        fn mac(ar: &mut [f64], ai: &mut [f64], xr: &[f64], xi: &[f64], hr: &[f64], hi: &[f64]) {
            for b in 0..ar.len() {
                ar[b] += xr[b] * hr[b] - xi[b] * hi[b];
                ai[b] += xr[b] * hi[b] + xi[b] * hr[b];
            }
        }
        let [acc_l, acc_r] = &mut self.acc_re[ziel];
        let [aci_l, aci_r] = &mut self.acc_im[ziel];
        let x = |kanal: usize| (&self.fdl_re[kanal][x0..x0 + bins], &self.fdl_im[kanal][x0..x0 + bins]);
        let h = |kern: usize| (&satz.re[kern][k0..k0 + bins], &satz.im[kern][k0..k0 + bins]);
        let ((xlr, xli), (xrr, xri)) = (x(0), x(1));
        match satz.art {
            KernArt::Einheit => {}
            KernArt::Gleich => {
                let (hr, hi) = h(0);
                mac(acc_l, aci_l, xlr, xli, hr, hi);
                mac(acc_r, aci_r, xrr, xri, hr, hi);
            }
            KernArt::Diagonal => {
                let ((h0r, h0i), (h1r, h1i)) = (h(0), h(1));
                mac(acc_l, aci_l, xlr, xli, h0r, h0i);
                mac(acc_r, aci_r, xrr, xri, h1r, h1i);
            }
            KernArt::Voll => {
                let ((h0r, h0i), (h1r, h1i), (h2r, h2i), (h3r, h3i)) = (h(0), h(1), h(2), h(3));
                mac(acc_l, aci_l, xlr, xli, h0r, h0i);
                mac(acc_l, aci_l, xrr, xri, h2r, h2i);
                mac(acc_r, aci_r, xrr, xri, h1r, h1i);
                mac(acc_r, aci_r, xlr, xli, h3r, h3i);
            }
        }
    }

    /// Produkte mit älteren Eingangsspektren bis einschließlich Kernteil `bis − 1` rechnen.
    fn vorarbeiten(&mut self, bis: usize) {
        let mit_alt = self.blende_rest > 0;
        while self.teil_naechst < bis.min(self.k) {
            let teil = self.teil_naechst;
            // Teil 1 gehört zum neuesten gespeicherten Spektrum, Teil 2 zu dem davor …
            let platz = (self.fdl_pos + self.k - (teil - 1)) % self.k;
            self.addieren(0, teil, platz);
            if mit_alt {
                self.addieren(1, teil, platz);
            }
            self.teil_naechst += 1;
        }
    }

    /// Ausgang eines Satzes für den fertigen Block aus seiner Summe (oder, ohne Kern, aus dem
    /// verzögerten Eingang).
    fn ausgeben(&mut self, ziel: usize) {
        let p = self.p;
        let satz = if ziel == 0 { self.aktiv } else { 1 - self.aktiv };
        if self.saetze[satz].art == KernArt::Einheit {
            // Sample i des Blocks: Eingang von vor `mitte` Samples (der Block ist schon ganz im Ring)
            let len = self.roh[0].len();
            let start = (self.roh_pos + len - p - self.mitte % len) % len;
            for kanal in 0..2 {
                for i in 0..p {
                    self.aus[ziel][kanal][i] = self.roh[kanal][(start + i) % len];
                }
            }
            return;
        }
        // Dual-Mono (L == R): eine rein reelle IFFT, bitgleich für L und R;
        // sonst Stereo `Y_L + i·Y_R` in einer komplexen Rückwärts-FFT (halbiert die IFFT-Last).
        let n2 = 2 * p;
        let (ar0, ai0) = (&self.acc_re[ziel][0], &self.acc_im[ziel][0]);
        let (ar1, ai1) = (&self.acc_re[ziel][1], &self.acc_im[ziel][1]);
        if ar0 == ar1 && ai0 == ai1 {
            self.arbeit_re[0] = ar0[0];
            self.arbeit_im[0] = ai0[0];
            self.arbeit_re[p] = ar0[p];
            self.arbeit_im[p] = ai0[p];
            for b in 1..p {
                self.arbeit_re[b] = ar0[b];
                self.arbeit_im[b] = ai0[b];
                self.arbeit_re[n2 - b] = ar0[b];
                self.arbeit_im[n2 - b] = -ai0[b];
            }
            self.fft.rechne(&mut self.arbeit_re, &mut self.arbeit_im, true);
            self.aus[ziel][0].copy_from_slice(&self.arbeit_re[p..n2]);
            self.aus[ziel][1].copy_from_slice(&self.arbeit_re[p..n2]);
        } else {
            self.arbeit_re[0] = ar0[0] - ai1[0];
            self.arbeit_im[0] = ai0[0] + ar1[0];
            self.arbeit_re[p] = ar0[p] - ai1[p];
            self.arbeit_im[p] = ai0[p] + ar1[p];
            for b in 1..p {
                self.arbeit_re[b] = ar0[b] - ai1[b];
                self.arbeit_im[b] = ai0[b] + ar1[b];
                self.arbeit_re[n2 - b] = ar0[b] + ai1[b];
                self.arbeit_im[n2 - b] = ar1[b] - ai0[b];
            }
            self.fft.rechne(&mut self.arbeit_re, &mut self.arbeit_im, true);
            self.aus[ziel][0].copy_from_slice(&self.arbeit_re[p..n2]);
            self.aus[ziel][1].copy_from_slice(&self.arbeit_im[p..n2]);
        }
    }

    /// Ein Eingangsblock ist voll: sein Spektrum ablegen, die Summen fertig rechnen, ausgeben,
    /// gegebenenfalls den Kern tauschen.
    fn block_fertig(&mut self) {
        let (p, bins, k) = (self.p, self.p + 1, self.k);
        let n2 = 2 * p;
        self.vorarbeiten(k);
        let mit_alt = self.blende_rest > 0;
        let platz = (self.fdl_pos + 1) % k;
        let off = platz * bins;
        // Dual-Mono (L == R): eine rein reelle Vorwärts-FFT (bitgleich für L und R);
        // sonst Stereo `L + i·R` in einer komplexen Vorwärts-FFT.
        if self.ein[0] == self.ein[1] {
            self.arbeit_re.copy_from_slice(&self.ein[0]);
            self.arbeit_im.fill(0.0);
            self.fft.rechne(&mut self.arbeit_re, &mut self.arbeit_im, false);
            self.fdl_re[0][off..off + bins].copy_from_slice(&self.arbeit_re[..bins]);
            self.fdl_im[0][off..off + bins].copy_from_slice(&self.arbeit_im[..bins]);
            self.fdl_re[1][off..off + bins].copy_from_slice(&self.arbeit_re[..bins]);
            self.fdl_im[1][off..off + bins].copy_from_slice(&self.arbeit_im[..bins]);
        } else {
            self.arbeit_re.copy_from_slice(&self.ein[0]);
            self.arbeit_im.copy_from_slice(&self.ein[1]);
            self.fft.rechne(&mut self.arbeit_re, &mut self.arbeit_im, false);
            self.fdl_re[0][off] = self.arbeit_re[0];
            self.fdl_im[0][off] = 0.0;
            self.fdl_re[1][off] = self.arbeit_im[0];
            self.fdl_im[1][off] = 0.0;
            self.fdl_re[0][off + p] = self.arbeit_re[p];
            self.fdl_im[0][off + p] = 0.0;
            self.fdl_re[1][off + p] = self.arbeit_im[p];
            self.fdl_im[1][off + p] = 0.0;
            for b in 1..p {
                let (ar, ai) = (self.arbeit_re[b], self.arbeit_im[b]);
                let (br, bi) = (self.arbeit_re[n2 - b], self.arbeit_im[n2 - b]);
                self.fdl_re[0][off + b] = 0.5 * (ar + br);
                self.fdl_im[0][off + b] = 0.5 * (ai - bi);
                self.fdl_re[1][off + b] = 0.5 * (ai + bi);
                self.fdl_im[1][off + b] = 0.5 * (br - ar);
            }
        }
        self.ein[0].copy_within(p..n2, 0);
        self.ein[1].copy_within(p..n2, 0);
        self.fdl_pos = platz;
        self.addieren(0, 0, platz);
        self.ausgeben(0);
        if mit_alt {
            self.addieren(1, 0, platz);
            self.ausgeben(1);
            self.lese_blende = Some(self.blende_bloecke - self.blende_rest);
            self.blende_rest -= 1;
        } else {
            self.lese_blende = None;
        }
        for satz in 0..2 {
            for kanal in 0..2 {
                self.acc_re[satz][kanal].fill(0.0);
                self.acc_im[satz][kanal].fill(0.0);
            }
        }
        self.teil_naechst = 1;
        self.pos = 0;
        // Kernwechsel: Der nächste gerechnete Block entsteht mit beiden Sätzen.
        if self.bereit && self.blende_rest == 0 && !mit_alt {
            self.aktiv = 1 - self.aktiv;
            self.bereit = false;
            self.blende_rest = self.blende_bloecke;
        }
    }

    /// Zwei Kanäle an Ort und Stelle rechnen (`l.len() == r.len()`, beliebige Länge).
    pub fn rechnen(&mut self, l: &mut [f64], r: &mut [f64]) {
        let p = self.p;
        let n = l.len().min(r.len());
        let len = self.roh[0].len();
        let blende_len = (self.blende_bloecke * p) as f64;
        for i in 0..n {
            let (xl, xr) = (l[i], r[i]);
            self.ein[0][p + self.pos] = xl;
            self.ein[1][p + self.pos] = xr;
            self.roh[0][self.roh_pos] = xl;
            self.roh[1][self.roh_pos] = xr;
            self.roh_pos += 1;
            if self.roh_pos == len {
                self.roh_pos = 0;
            }
            match self.lese_blende {
                None => {
                    l[i] = self.aus[0][0][self.pos];
                    r[i] = self.aus[0][1][self.pos];
                }
                Some(platz) => {
                    let w = gewicht(((platz * p + self.pos + 1) as f64 / blende_len).min(1.0));
                    let (al, ar) = (self.aus[1][0][self.pos], self.aus[1][1][self.pos]);
                    l[i] = al + (self.aus[0][0][self.pos] - al) * w;
                    r[i] = ar + (self.aus[0][1][self.pos] - ar) * w;
                }
            }
            self.pos += 1;
            if self.pos == p {
                self.block_fertig();
            }
        }
        // anteilig vorarbeiten: nach `pos` von `P` Samples der entsprechende Teil der Produkte
        if self.k > 1 {
            self.vorarbeiten(1 + (self.pos * (self.k - 1)).div_ceil(p));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rausch(n: usize, saat: u64) -> Vec<f64> {
        let mut z = saat | 1;
        (0..n)
            .map(|_| {
                z ^= z << 13;
                z ^= z >> 7;
                z ^= z << 17;
                (z >> 11) as f64 / (1u64 << 52) as f64 - 1.0
            })
            .collect()
    }

    #[test]
    fn fft_hin_und_zurueck_und_gegen_die_summe() {
        for n in [2usize, 8, 64, 1024] {
            let fft = Fft::neu(n);
            let (x, y) = (rausch(n, 3), rausch(n, 4));
            let (mut re, mut im) = (x.clone(), y.clone());
            fft.rechne(&mut re, &mut im, false);
            // gegen die Definition
            for k in [0, 1, n / 2, n - 1] {
                let (mut sr, mut si) = (0.0, 0.0);
                for i in 0..n {
                    let w = -2.0 * PI * (k * i) as f64 / n as f64;
                    sr += x[i] * w.cos() - y[i] * w.sin();
                    si += x[i] * w.sin() + y[i] * w.cos();
                }
                assert!((re[k] - sr).abs() < 1e-9 && (im[k] - si).abs() < 1e-9, "n {n} k {k}");
            }
            fft.rechne(&mut re, &mut im, true);
            for i in 0..n {
                assert!((re[i] - x[i]).abs() < 1e-12 && (im[i] - y[i]).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn fft_in_scheiben_ist_bitgleich() {
        let n = 4096;
        let fft = Fft::neu(n);
        let (x, y) = (rausch(n, 5), rausch(n, 6));
        for invers in [false, true] {
            let (mut re, mut im) = (x.clone(), y.clone());
            fft.rechne(&mut re, &mut im, invers);
            for scheibe in [1i64, 7, 100, 5000] {
                let (mut sr, mut si) = (x.clone(), y.clone());
                let mut lauf = FftLauf::default();
                let mut runden = 0;
                loop {
                    let mut budget = scheibe;
                    runden += 1;
                    if fft.weiter(&mut lauf, &mut sr, &mut si, invers, &mut budget) {
                        break;
                    }
                }
                assert!(runden as i64 >= fft.aufwand() as i64 / scheibe / 2, "die Arbeit verteilt sich: {runden} Runden bei {scheibe}");
                assert_eq!((sr, si), (re.clone(), im.clone()), "Scheibe {scheibe}");
            }
        }
    }

    /// Kern aus Abgriffen in den Satz im Bau legen.
    fn kern_setzen(f: &mut Faltung, art: KernArt, abgriffe: &[&[f64]]) {
        let (p, k) = (f.block(), f.teile());
        let fft = Fft::neu(2 * p);
        let satz = f.bau();
        satz.art = art;
        for (e, a) in abgriffe.iter().enumerate() {
            for t in 0..k {
                let mut re = vec![0.0; 2 * p];
                let mut im = vec![0.0; 2 * p];
                re[..p].copy_from_slice(&a[t * p..(t + 1) * p]);
                fft.rechne(&mut re, &mut im, false);
                satz.re[e][t * (p + 1)..(t + 1) * (p + 1)].copy_from_slice(&re[..p + 1]);
                satz.im[e][t * (p + 1)..(t + 1) * (p + 1)].copy_from_slice(&im[..p + 1]);
            }
        }
    }

    /// Faltung nach der Definition, um `latenz` verzögert.
    fn direkt(x: &[f64], kern: &[f64], verz: usize) -> Vec<f64> {
        (0..x.len()).map(|n| (0..kern.len()).filter(|j| n >= verz + j).map(|j| kern[j] * x[n - verz - j]).sum()).collect()
    }

    #[test]
    fn faltet_wie_die_definition_bei_jeder_blockgroesse() {
        let (p, k) = (16, 5);
        let kern: Vec<f64> = rausch(p * k, 11).iter().enumerate().map(|(i, v)| v * (-(i as f64) / 30.0).exp()).collect();
        let x = rausch(700, 12);
        let y = rausch(700, 13);
        let soll_l = direkt(&x, &kern, p);
        let soll_r = direkt(&y, &kern, p);
        let mut erster: Option<Vec<f64>> = None;
        for block in [1usize, 3, 16, 17, 64, 700] {
            let mut f = Faltung::neu(p, k, 0, 1);
            kern_setzen(&mut f, KernArt::Gleich, &[&kern]);
            f.sofort_uebernehmen();
            let (mut l, mut r) = (x.clone(), y.clone());
            for (a, b) in l.chunks_mut(block).zip(r.chunks_mut(block)) {
                f.rechnen(a, b);
            }
            for i in 0..x.len() {
                assert!((l[i] - soll_l[i]).abs() < 1e-11 && (r[i] - soll_r[i]).abs() < 1e-11, "Block {block}, Sample {i}: {} statt {}", l[i], soll_l[i]);
            }
            // unabhängig von der Blockgröße Bit für Bit gleich
            match &erster {
                None => erster = Some(l),
                Some(e) => assert_eq!(&l, e, "Block {block}"),
            }
        }
    }

    #[test]
    fn vier_kerne_und_reine_verzoegerung() {
        let (p, k, mitte) = (8, 4, 13);
        let kerne: Vec<Vec<f64>> = (0..4).map(|i| rausch(p * k, 20 + i)).collect();
        let (x, y) = (rausch(300, 31), rausch(300, 32));
        let mut f = Faltung::neu(p, k, mitte, 1);
        kern_setzen(&mut f, KernArt::Voll, &[&kerne[0], &kerne[1], &kerne[2], &kerne[3]]);
        f.sofort_uebernehmen();
        let (mut l, mut r) = (x.clone(), y.clone());
        f.rechnen(&mut l, &mut r);
        let (ll, rr, lr, rl) = (direkt(&x, &kerne[0], p), direkt(&y, &kerne[1], p), direkt(&y, &kerne[2], p), direkt(&x, &kerne[3], p));
        for i in 0..300 {
            assert!((l[i] - ll[i] - lr[i]).abs() < 1e-11 && (r[i] - rr[i] - rl[i]).abs() < 1e-11, "{i}");
        }
        // ohne Kern: Verzögerung um Block und Kernmitte, Bit für Bit
        let mut f = Faltung::neu(p, k, mitte, 1);
        assert_eq!((f.art(), f.latenz()), (KernArt::Einheit, p + mitte));
        let (mut l, mut r) = (x.clone(), y.clone());
        for (a, b) in l.chunks_mut(5).zip(r.chunks_mut(5)) {
            f.rechnen(a, b);
        }
        for i in 0..300 {
            let (sl, sr) = if i >= p + mitte { (x[i - p - mitte], y[i - p - mitte]) } else { (0.0, 0.0) };
            assert_eq!((l[i], r[i]), (sl, sr), "{i}");
        }
    }

    #[test]
    fn kernwechsel_blendet_ohne_sprung_und_endet_beim_neuen_kern() {
        let (p, k) = (32, 2);
        // alter Kern: Verstärkung 1 in der Mitte; neuer: Verstärkung 0,25
        let mut alt = vec![0.0; p * k];
        alt[5] = 1.0;
        let mut neu = vec![0.0; p * k];
        neu[5] = 0.25;
        let mut f = Faltung::neu(p, k, 5, 3);
        kern_setzen(&mut f, KernArt::Gleich, &[&alt]);
        f.sofort_uebernehmen();
        let mut aus = Vec::new();
        let block = |f: &mut Faltung, n: usize, aus: &mut Vec<f64>| {
            let (mut l, mut r) = (vec![1.0; n], vec![1.0; n]);
            f.rechnen(&mut l, &mut r);
            aus.extend(l);
        };
        block(&mut f, 100, &mut aus);
        assert!(f.frei());
        kern_setzen(&mut f, KernArt::Gleich, &[&neu]);
        f.uebernehmen();
        assert!(!f.frei());
        block(&mut f, 400, &mut aus);
        assert!(f.frei(), "nach der Blende ist der andere Satz wieder frei");
        // eingeschwungen 1, dann weich nach 0,25, nie darüber oder darunter, kein Sprung
        assert!((aus[99] - 1.0).abs() < 1e-12 && (aus[499] - 0.25).abs() < 1e-12);
        let mut wechsel = 0;
        for i in 60..500 {
            let d = aus[i] - aus[i - 1];
            assert!(d <= 1e-12 && d > -0.75 * 1.5001 / (3 * p) as f64 - 1e-12, "Sample {i}: Schritt {d}");
            assert!(aus[i] <= 1.0 + 1e-12 && aus[i] >= 0.25 - 1e-12);
            if d < -1e-9 {
                wechsel += 1;
            }
        }
        assert!((3 * p - 4..=3 * p).contains(&wechsel), "die Blende dauert drei Blöcke: {wechsel} Samples");
    }
}
