//! EQ-Angleich („EQ Match“): aus dem Langzeitspektrum des Eingangs und einem Bezugsspektrum die
//! Bänder bestimmen, die den Eingang wie den Bezug klingen lassen.
//!
//! Reine Rechnung für die Oberfläche, **nie im Audio-Thread** (reserviert Speicher).
//!
//! # Ablauf (wie beim Vorbild, Handbuch „EQ Match“) (B)
//! 1. Zwei [`Mittelspektrum`] sammeln, bis sie sich kaum noch ändern (meist unter 30 s): eines
//!    vom Eingang des EQ, eines vom Bezug (externe Sidechain, eine andere Spur, eine Datei).
//!    Gefüttert wird aus den Analyzer-Abgriffen ([`Mittelspektrum::aufnehmen`]) oder mit
//!    Samples ([`Mittelspektrum::hinzufuegen`]). Ein gespeichertes Bezugsspektrum ist einfach
//!    eine aufbewahrte [`Kurve`].
//! 2. [`differenz`]: Bezug minus Eingang in dB auf einem festen Frequenzraster, ohne den
//!    Pegelunterschied der beiden (ihr gewichteter Median: angeglichen wird die Klangfarbe,
//!    nicht die Lautstärke). Das ist die Linie, die die Oberfläche zeigt.
//! 3. [`baender_bestimmen`]: `n` Bänder (Glocken, dazu höchstens ein Tiefen- und ein
//!    Höhen-Shelf), deren Summe die Differenz am besten trifft. Ein Schieber wählt `n`;
//!    [`anzahl_vorschlagen`] nennt die kleinste Zahl, die eine Toleranz hält.
//!
//! # Verfahren der Anpassung (A)
//! Das Vorbild veröffentlicht sein Verfahren nicht. Hier: Die Kurven der Bänder addieren sich
//! in dB ([`super::soll`]), gesucht ist das kleinste gewichtete Fehlerquadrat in dB auf dem
//! Raster. Band für Band kommt dort dazu, wo der Rest am größten ist (als Glocke, oder als
//! Shelf am Rand, je nachdem, was den Rest stärker senkt); nach jedem neuen Band werden alle
//! Bänder gemeinsam nachgestellt (Levenberg-Marquardt über Frequenz, Gain und Güte).
use super::soll;
use crate::bausteine::abgriff::{ABGRIFF_LAENGE, Abgriff};
use osynth_modell::{EQ_BAENDER, EqBand, EqTyp};
use rustfft::num_complex::Complex32;
use rustfft::{Fft, FftPlanner};
use std::sync::Arc;

/// Punkte je Oktave des Frequenzrasters
pub const RASTER_JE_OKTAVE: usize = 24;
/// tiefste Frequenz des Rasters in Hz
pub const RASTER_START_HZ: f64 = 20.0;
/// Zahl der Rasterpunkte: 20 Hz … 20,48 kHz
pub const RASTER_PUNKTE: usize = 10 * RASTER_JE_OKTAVE + 1;
/// Glättung des Langzeitspektrums in Oktaven, wenn nichts anderes verlangt ist
pub const GLAETTUNG_OKTAVEN: f64 = 1.0 / 6.0;
/// So weit unter seinem lautesten Punkt zählt ein Spektrum noch voll; darunter verliert die
/// Differenz an Gewicht (dort misst man nur noch Rauschen)
pub const GEWICHT_VOLL_DB: f64 = 50.0;
/// … und so weit darunter zählt sie gar nicht mehr
pub const GEWICHT_NULL_DB: f64 = 70.0;
/// Grenzen der bestimmten Bänder
pub const GAIN_GRENZE_DB: f64 = 30.0;
pub const Q_MIN: f64 = 0.2;
pub const Q_MAX: f64 = 12.0;
pub const FREQ_MIN: f64 = 20.0;
pub const FREQ_MAX: f64 = 20_000.0;
/// Bänder mit weniger Gain fallen aus dem Ergebnis
pub const GAIN_MIN_DB: f64 = 0.05;

/// Frequenz des Rasterpunkts `i`.
pub fn raster_frequenz(i: usize) -> f64 {
    RASTER_START_HZ * 2f64.powf(i as f64 / RASTER_JE_OKTAVE as f64)
}

/// Pegel in dB je Rasterpunkt ([`raster_frequenz`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Kurve {
    pub db: Vec<f64>,
}

impl Kurve {
    pub fn flach(db: f64) -> Kurve {
        Kurve { db: vec![db; RASTER_PUNKTE] }
    }

    /// Kurve aus einer Funktion der Frequenz.
    pub fn aus(f: impl Fn(f64) -> f64) -> Kurve {
        Kurve { db: (0..RASTER_PUNKTE).map(|i| f(raster_frequenz(i))).collect() }
    }

    /// Summe der Soll-Kurven von Bändern (jedes mit seinem eigenen Gain; `an` zählt).
    pub fn aus_baendern(baender: &[EqBand]) -> Kurve {
        Kurve::aus(|f| baender.iter().filter(|b| b.an).map(|b| soll::band_db(b, b.gain_db, f)).sum())
    }

    /// Wert bei der Frequenz `f`, zwischen den Rasterpunkten linear über log f.
    pub fn bei(&self, f: f64) -> f64 {
        let x = ((f.max(1e-3) / RASTER_START_HZ).log2() * RASTER_JE_OKTAVE as f64).clamp(0.0, (self.db.len() - 1) as f64);
        let i = (x.floor() as usize).min(self.db.len() - 2);
        self.db[i] + (self.db[i + 1] - self.db[i]) * (x - i as f64)
    }
}

/// Gemitteltes Langzeitspektrum (Welch: Hann-Fenster, halbe Überlappung, Mittel der Leistung).
pub struct Mittelspektrum {
    abtastrate: f64,
    fft: Arc<dyn Fft<f32>>,
    fenster: Vec<f32>,
    /// Samples, die noch auf ihr Fenster warten (höchstens eine Fensterlänge)
    warten: Vec<f32>,
    arbeit: Vec<Complex32>,
    /// Summe der Leistung je Linie
    summe: Vec<f64>,
    fenster_anzahl: u64,
    /// Stand des Abgriffs beim letzten [`Mittelspektrum::aufnehmen`]
    stand: Option<u64>,
    lese: Vec<f32>,
}

impl Mittelspektrum {
    /// `groesse`: Fensterlänge (Zweierpotenz, 1024 … 16384). 8192 löst bei 48 kHz 6 Hz auf.
    pub fn neu(groesse: usize, abtastrate: f64) -> Mittelspektrum {
        let n = groesse.next_power_of_two().clamp(1024, 16_384);
        Mittelspektrum {
            abtastrate: abtastrate.max(1.0),
            fft: FftPlanner::new().plan_fft_forward(n),
            fenster: (0..n).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos()).collect(),
            warten: Vec::with_capacity(n),
            arbeit: vec![Complex32::default(); n],
            summe: vec![0.0; n / 2 + 1],
            fenster_anzahl: 0,
            stand: None,
            lese: Vec::new(),
        }
    }

    pub fn abtastrate(&self) -> f64 {
        self.abtastrate
    }

    /// Zahl der gemittelten Fenster.
    pub fn fenster_anzahl(&self) -> u64 {
        self.fenster_anzahl
    }

    /// Länge des gemittelten Signals in Sekunden.
    pub fn dauer_s(&self) -> f64 {
        if self.fenster_anzahl == 0 { 0.0 } else { (self.fenster_anzahl + 1) as f64 * (self.fenster.len() / 2) as f64 / self.abtastrate }
    }

    /// Von vorn beginnen.
    pub fn zuruecksetzen(&mut self) {
        self.warten.clear();
        self.summe.fill(0.0);
        self.fenster_anzahl = 0;
        self.stand = None;
    }

    fn ein_fenster(&mut self) {
        let n = self.fenster.len();
        for ((a, s), f) in self.arbeit.iter_mut().zip(&self.warten).zip(&self.fenster) {
            *a = Complex32::new(if s.is_finite() { s * f } else { 0.0 }, 0.0);
        }
        self.fft.process(&mut self.arbeit);
        // Sinus mit Spitze 1 genau auf einer Linie → Leistung 1 (0 dB) auf dieser Linie
        let norm = 2.0 / (0.5 * n as f64);
        for (s, a) in self.summe.iter_mut().zip(&self.arbeit) {
            let b = a.norm() as f64 * norm;
            *s += b * b;
        }
        self.fenster_anzahl += 1;
        self.warten.drain(..n / 2);
    }

    /// Mono-Samples anhängen.
    pub fn hinzufuegen(&mut self, samples: &[f32]) {
        let n = self.fenster.len();
        for s in samples {
            self.warten.push(*s);
            if self.warten.len() == n {
                self.ein_fenster();
            }
        }
    }

    /// Stereo-Samples anhängen (gemittelt wird die Summe `(l + r) / 2`, wie im Abgriff).
    pub fn hinzufuegen_stereo(&mut self, l: &[f32], r: &[f32]) {
        let n = self.fenster.len();
        for (a, b) in l.iter().zip(r) {
            self.warten.push(0.5 * (a + b));
            if self.warten.len() == n {
                self.ein_fenster();
            }
        }
    }

    /// Was seit dem letzten Aufruf im Abgriff dazugekommen ist, anhängen. Der erste Aufruf
    /// merkt sich nur den Stand. Kam mehr dazu, als der Abgriff fasst, fehlt der Anfang; das
    /// Mittel stört das nicht. Liefert die Zahl der übernommenen Samples.
    pub fn aufnehmen(&mut self, abgriff: &Abgriff) -> usize {
        let stand = abgriff.stand();
        let Some(vorher) = self.stand.replace(stand) else { return 0 };
        let neu = (stand.saturating_sub(vorher) as usize).min(ABGRIFF_LAENGE);
        if neu == 0 {
            return 0;
        }
        let mut lese = std::mem::take(&mut self.lese);
        lese.resize(neu, 0.0);
        abgriff.lesen(&mut lese);
        self.hinzufuegen(&lese);
        self.lese = lese;
        neu
    }

    /// Mittlere Leistung in dB bei der Linie `k` (0 dB = Sinus mit Spitze 1).
    fn linie(&self, k: usize) -> f64 {
        self.summe[k.min(self.summe.len() - 1)] / self.fenster_anzahl.max(1) as f64
    }

    /// Das Spektrum auf dem Raster, über `glaettung` Oktaven gemittelt (Leistung). Vor dem
    /// ersten Fenster: −200 dB überall.
    pub fn kurve(&self, glaettung: f64) -> Kurve {
        if self.fenster_anzahl == 0 {
            return Kurve::flach(-200.0);
        }
        let n = self.fenster.len() as f64;
        let je_hz = n / self.abtastrate;
        let oben = (self.summe.len() - 1) as f64;
        let halb = 2f64.powf(0.5 * glaettung.max(0.0));
        Kurve::aus(|f| {
            let (a, b) = ((f / halb * je_hz).min(oben), (f * halb * je_hz).min(oben));
            let (ka, kb) = (a.ceil() as usize, b.floor() as usize);
            let p = if kb >= ka + 1 {
                (ka..=kb).map(|k| self.linie(k)).sum::<f64>() / (kb - ka + 1) as f64
            } else {
                // schmaler als der Linienabstand: zwischen den Nachbarlinien interpolieren
                let x = (f * je_hz).min(oben);
                let k = (x.floor() as usize).min(self.summe.len() - 2);
                let t = x - k as f64;
                self.linie(k) * (1.0 - t) + self.linie(k + 1) * t
            };
            10.0 * p.max(1e-20).log10()
        })
    }
}

/// Differenz zweier Spektren mit dem Gewicht jedes Rasterpunkts.
#[derive(Clone, Debug, PartialEq)]
pub struct Differenz {
    /// Bezug minus Eingang in dB, ohne den Pegelunterschied
    pub kurve: Kurve,
    /// 0 … 1 je Rasterpunkt: Wo eines der Spektren im Rauschen liegt, zählt die Differenz nicht
    pub gewicht: Vec<f64>,
    /// der abgezogene Pegelunterschied in dB (Median der Differenz; Bezug lauter = positiv)
    pub versatz_db: f64,
}

/// Bezug minus Eingang. Siehe den Modulkopf, Schritt 2.
pub fn differenz(eingang: &Kurve, referenz: &Kurve) -> Differenz {
    let n = eingang.db.len().min(referenz.db.len());
    let gewicht_von = |k: &Kurve| -> Vec<f64> {
        let spitze = k.db[..n].iter().copied().fold(f64::NEG_INFINITY, f64::max);
        k.db[..n].iter().map(|d| ((d - (spitze - GEWICHT_NULL_DB)) / (GEWICHT_NULL_DB - GEWICHT_VOLL_DB)).clamp(0.0, 1.0)).collect()
    };
    let (ge, gr) = (gewicht_von(eingang), gewicht_von(referenz));
    let gewicht: Vec<f64> = ge.iter().zip(&gr).map(|(a, b)| if a.is_finite() && b.is_finite() { a.min(*b) } else { 0.0 }).collect();
    let mut d: Vec<f64> = (0..n).map(|i| referenz.db[i] - eingang.db[i]).map(|v| if v.is_finite() { v } else { 0.0 }).collect();
    let versatz_db = median(&d, &gewicht);
    for (v, g) in d.iter_mut().zip(&gewicht) {
        // ohne Gewicht keine Aussage: die Linie läuft dort auf 0 dB zurück
        *v = ((*v - versatz_db) * g).clamp(-GAIN_GRENZE_DB, GAIN_GRENZE_DB);
    }
    Differenz { kurve: Kurve { db: d }, gewicht, versatz_db }
}

/// Gewichteter Median: der Wert, unter und über dem je die Hälfte des Gewichts liegt (0 ohne
/// Gewicht). Als Pegelunterschied zweier Spektren taugt er besser als das Mittel: Eine Glocke
/// oder ein Shelf in der Differenz verschiebt ihn kaum, und die Bänder können einen
/// gleichmäßigen Rest nicht nachbilden.
fn median(werte: &[f64], gewicht: &[f64]) -> f64 {
    let mut paare: Vec<(f64, f64)> = werte.iter().zip(gewicht).filter(|(_, g)| **g > 0.0).map(|(v, g)| (*v, *g)).collect();
    paare.sort_by(|a, b| a.0.total_cmp(&b.0));
    let halb = 0.5 * paare.iter().map(|p| p.1).sum::<f64>();
    let mut summe = 0.0;
    for (v, g) in &paare {
        summe += g;
        if summe >= halb {
            return *v;
        }
    }
    0.0
}

/// Ergebnis der Anpassung.
#[derive(Clone, Debug, PartialEq)]
pub struct Angleich {
    /// die Bänder, nach Frequenz aufsteigend, auf den Plätzen 0, 1, 2 …
    pub baender: Vec<EqBand>,
    /// gewichteter mittlerer Fehler (Effektivwert) in dB
    pub fehler_db: f64,
    /// größter Fehler in dB (an Punkten mit Gewicht über 0,5)
    pub groesster_fehler_db: f64,
}

/// Ein Band der Anpassung: (Art, ln f, Gain in dB, ln Q).
#[derive(Clone, Copy, Debug)]
struct Glied {
    typ: EqTyp,
    lf: f64,
    g: f64,
    lq: f64,
}

impl Glied {
    fn band(&self, platz: u8) -> EqBand {
        EqBand { typ: self.typ, gain_db: self.g, q: self.lq.exp(), flanke: 12, ..EqBand::neu(platz, self.lf.exp()) }
    }

    fn begrenzen(&mut self) {
        self.lf = self.lf.clamp(FREQ_MIN.ln(), FREQ_MAX.ln());
        self.g = self.g.clamp(-GAIN_GRENZE_DB, GAIN_GRENZE_DB);
        self.lq = if self.typ == EqTyp::Glocke { self.lq.clamp(Q_MIN.ln(), Q_MAX.ln()) } else { soll::Q0.ln() };
    }

    /// freie Größen: Glocke 3 (ln f, Gain, ln Q), Shelf 2
    fn frei(&self) -> usize {
        if self.typ == EqTyp::Glocke { 3 } else { 2 }
    }

    fn groesse(&mut self, i: usize) -> &mut f64 {
        match i {
            0 => &mut self.lf,
            1 => &mut self.g,
            _ => &mut self.lq,
        }
    }

    fn kurve(&self, freq: &[f64], aus: &mut [f64]) {
        let b = self.band(0);
        for (a, f) in aus.iter_mut().zip(freq) {
            *a = soll::band_db(&b, b.gain_db, *f);
        }
    }
}

/// Lineares Gleichungssystem `a · x = b` lösen (Gauß mit Zeilentausch); `None`, wenn es keine
/// eindeutige Lösung hat.
fn loesen(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for s in 0..n {
        let p = (s..n).max_by(|x, y| a[*x][s].abs().total_cmp(&a[*y][s].abs()))?;
        if !(a[p][s].abs() > 1e-300) {
            return None;
        }
        a.swap(s, p);
        b.swap(s, p);
        for z in s + 1..n {
            let f = a[z][s] / a[s][s];
            if f != 0.0 {
                for k in s..n {
                    a[z][k] -= f * a[s][k];
                }
                b[z] -= f * b[s];
            }
        }
    }
    let mut x = vec![0.0; n];
    for s in (0..n).rev() {
        let summe: f64 = (s + 1..n).map(|k| a[s][k] * x[k]).sum();
        x[s] = (b[s] - summe) / a[s][s];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

struct Aufgabe<'a> {
    freq: Vec<f64>,
    ziel: &'a [f64],
    gewicht: Vec<f64>,
}

impl Aufgabe<'_> {
    fn modell(&self, glieder: &[Glied]) -> Vec<f64> {
        let mut summe = vec![0.0; self.freq.len()];
        let mut eins = vec![0.0; self.freq.len()];
        for g in glieder {
            g.kurve(&self.freq, &mut eins);
            for (s, e) in summe.iter_mut().zip(&eins) {
                *s += e;
            }
        }
        summe
    }

    /// gewichtete Fehlerquadratsumme
    fn kosten(&self, modell: &[f64]) -> f64 {
        modell.iter().zip(self.ziel).zip(&self.gewicht).map(|((m, z), w)| w * (m - z) * (m - z)).sum()
    }

    /// Levenberg-Marquardt über die Glieder `frei` (Indizes); die anderen bleiben stehen.
    fn nachstellen(&self, glieder: &mut [Glied], frei: &[usize], runden: usize) -> f64 {
        let n = self.freq.len();
        let mut modell = self.modell(glieder);
        let mut kosten = self.kosten(&modell);
        let mut lambda = 1e-2;
        let groessen: Vec<(usize, usize)> = frei.iter().flat_map(|&i| (0..glieder[i].frei()).map(move |k| (i, k))).collect();
        let m = groessen.len();
        if m == 0 {
            return kosten;
        }
        let mut basis = vec![0.0; n];
        let mut verschoben = vec![0.0; n];
        for _ in 0..runden {
            // Ableitungen: je Größe nur die Kurve des eigenen Glieds neu rechnen
            let mut jac = vec![vec![0.0; n]; m];
            for (spalte, &(i, k)) in groessen.iter().enumerate() {
                glieder[i].kurve(&self.freq, &mut basis);
                let mut g = glieder[i];
                let h = 1e-4;
                *g.groesse(k) += h;
                g.kurve(&self.freq, &mut verschoben);
                for j in 0..n {
                    jac[spalte][j] = (verschoben[j] - basis[j]) / h;
                }
            }
            let mut jtj = vec![vec![0.0; m]; m];
            let mut jtr = vec![0.0; m];
            for a in 0..m {
                for b in a..m {
                    let s: f64 = (0..n).map(|j| self.gewicht[j] * jac[a][j] * jac[b][j]).sum();
                    jtj[a][b] = s;
                    jtj[b][a] = s;
                }
                jtr[a] = (0..n).map(|j| self.gewicht[j] * jac[a][j] * (modell[j] - self.ziel[j])).sum();
            }
            let mut besser = false;
            for _ in 0..8 {
                let mut a = jtj.clone();
                for (d, zeile) in a.iter_mut().enumerate() {
                    zeile[d] += lambda * (jtj[d][d] + 1e-9);
                }
                let Some(schritt) = loesen(a, jtr.iter().map(|v| -v).collect()) else {
                    lambda *= 10.0;
                    continue;
                };
                let mut versuch: Vec<Glied> = glieder.to_vec();
                for (&(i, k), s) in groessen.iter().zip(&schritt) {
                    // Schrittweite begrenzen: höchstens eine Oktave, 12 dB, Faktor 2 in der Güte
                    let grenze = [std::f64::consts::LN_2, 12.0, std::f64::consts::LN_2][k];
                    *versuch[i].groesse(k) += s.clamp(-grenze, grenze);
                }
                for g in versuch.iter_mut() {
                    g.begrenzen();
                }
                let modell_neu = self.modell(&versuch);
                let kosten_neu = self.kosten(&modell_neu);
                if kosten_neu < kosten {
                    let gewinn = kosten - kosten_neu;
                    glieder.copy_from_slice(&versuch);
                    modell = modell_neu;
                    kosten = kosten_neu;
                    lambda = (lambda * 0.3).max(1e-9);
                    besser = gewinn > 1e-12 * (1.0 + kosten);
                    break;
                }
                lambda *= 10.0;
            }
            if !besser {
                break;
            }
        }
        kosten
    }
}

/// Güte einer Glocke, deren Kurve `breite` Oktaven weit über dem halben Gain (in dB) liegt.
fn guete_aus_breite(breite: f64) -> f64 {
    let b = 2f64.powf(breite.clamp(0.05, 6.0));
    (b.sqrt() / (b - 1.0)).clamp(Q_MIN, Q_MAX)
}

/// `anzahl` Bänder (1 … 24) bestimmen, deren Summe `ziel` (dB auf dem Raster) am besten
/// trifft. `gewicht`: 0 … 1 je Rasterpunkt, `None` = überall 1. Bänder ohne Wirkung (Gain
/// unter [`GAIN_MIN_DB`]) fallen weg; das Ergebnis kann also weniger Bänder haben.
pub fn baender_bestimmen(ziel: &Kurve, gewicht: Option<&[f64]>, anzahl: usize) -> Angleich {
    let n = ziel.db.len().min(RASTER_PUNKTE);
    let anzahl = anzahl.clamp(1, EQ_BAENDER);
    let sauber: Vec<f64> = ziel.db[..n].iter().map(|v| if v.is_finite() { v.clamp(-2.0 * GAIN_GRENZE_DB, 2.0 * GAIN_GRENZE_DB) } else { 0.0 }).collect();
    let aufgabe = Aufgabe {
        freq: (0..n).map(raster_frequenz).collect(),
        ziel: &sauber,
        gewicht: (0..n).map(|i| gewicht.and_then(|g| g.get(i)).copied().filter(|g| g.is_finite()).unwrap_or(1.0).clamp(0.0, 1.0)).collect(),
    };
    let gesamt: f64 = aufgabe.gewicht.iter().sum::<f64>().max(1e-12);
    let mut glieder: Vec<Glied> = Vec::new();
    let mut kosten = aufgabe.kosten(&vec![0.0; n]);
    while glieder.len() < anzahl && (kosten / gesamt).sqrt() > 1e-3 {
        let modell = aufgabe.modell(&glieder);
        let rest: Vec<f64> = (0..n).map(|i| aufgabe.ziel[i] - modell[i]).collect();
        // --- Kandidaten für das nächste Band ---
        let mut kandidaten: Vec<Glied> = Vec::new();
        // Glocke am größten Rest (über drei Punkte gemittelt)
        let glatt = |i: usize| (rest[i.saturating_sub(1)] + rest[i] + rest[(i + 1).min(n - 1)]) / 3.0;
        if let Some(spitze) = (0..n).max_by(|a, b| (glatt(*a).abs() * aufgabe.gewicht[*a]).total_cmp(&(glatt(*b).abs() * aufgabe.gewicht[*b]))) {
            let g = rest[spitze];
            let halb = |richtung: isize| -> f64 {
                let mut i = spitze as isize;
                while i > 0 && (i as usize) < n - 1 && rest[i as usize] * g.signum() > 0.5 * g.abs() {
                    i += richtung;
                }
                (i - spitze as isize).unsigned_abs() as f64 / RASTER_JE_OKTAVE as f64
            };
            let breite = halb(-1) + halb(1);
            kandidaten.push(Glied { typ: EqTyp::Glocke, lf: aufgabe.freq[spitze].ln(), g, lq: guete_aus_breite(breite).ln() });
        }
        // Shelf an den Rändern, wenn es dort noch keines gibt
        let rand = RASTER_JE_OKTAVE / 2;
        if !glieder.iter().any(|g| g.typ == EqTyp::TiefenRegal) && n > 4 * rand {
            let g = rest[..rand].iter().sum::<f64>() / rand as f64;
            let ecke = (0..n).find(|i| rest[*i] * g.signum() < 0.5 * g.abs()).unwrap_or(n / 3);
            kandidaten.push(Glied { typ: EqTyp::TiefenRegal, lf: aufgabe.freq[ecke].clamp(30.0, 2000.0).ln(), g, lq: soll::Q0.ln() });
        }
        if !glieder.iter().any(|g| g.typ == EqTyp::HoehenRegal) && n > 4 * rand {
            let g = rest[n - rand..].iter().sum::<f64>() / rand as f64;
            let ecke = (0..n).rev().find(|i| rest[*i] * g.signum() < 0.5 * g.abs()).unwrap_or(2 * n / 3);
            kandidaten.push(Glied { typ: EqTyp::HoehenRegal, lf: aufgabe.freq[ecke].clamp(500.0, 16_000.0).ln(), g, lq: soll::Q0.ln() });
        }
        // jeden Kandidaten allein gegen den Rest stellen, den besten nehmen
        let neu = glieder.len();
        let mut bester: Option<(f64, Glied)> = None;
        for mut k in kandidaten {
            k.begrenzen();
            glieder.push(k);
            let c = aufgabe.nachstellen(&mut glieder, &[neu], 12);
            let g = glieder.pop().expect("eben angehängt");
            if bester.as_ref().is_none_or(|(b, _)| c < *b) {
                bester = Some((c, g));
            }
        }
        let Some((_, g)) = bester else { break };
        glieder.push(g);
        // alle gemeinsam nachstellen
        let alle: Vec<usize> = (0..glieder.len()).collect();
        let danach = aufgabe.nachstellen(&mut glieder, &alle, 25);
        if !(danach < kosten * (1.0 - 1e-9)) && glieder.len() > 1 {
            // das neue Band bringt nichts mehr
            if g.g.abs() < GAIN_MIN_DB {
                glieder.pop();
            }
            break;
        }
        kosten = danach;
    }
    let alle: Vec<usize> = (0..glieder.len()).collect();
    aufgabe.nachstellen(&mut glieder, &alle, 40);
    glieder.retain(|g| g.g.abs() >= GAIN_MIN_DB);
    glieder.sort_by(|a, b| a.lf.total_cmp(&b.lf));
    let modell = aufgabe.modell(&glieder);
    let fehler_db = (aufgabe.kosten(&modell) / gesamt).sqrt();
    let groesster_fehler_db = (0..n).filter(|i| aufgabe.gewicht[*i] > 0.5).map(|i| (modell[i] - aufgabe.ziel[i]).abs()).fold(0.0, f64::max);
    Angleich { baender: glieder.iter().enumerate().map(|(i, g)| g.band(i as u8)).collect(), fehler_db, groesster_fehler_db }
}

/// Kleinste Zahl von Bändern (1 … `hoechstens`), mit der der mittlere Fehler unter
/// `toleranz_db` bleibt; sonst `hoechstens`. Liefert auch das Ergebnis dazu.
pub fn anzahl_vorschlagen(ziel: &Kurve, gewicht: Option<&[f64]>, toleranz_db: f64, hoechstens: usize) -> (usize, Angleich) {
    let hoechstens = hoechstens.clamp(1, EQ_BAENDER);
    let mut letztes = baender_bestimmen(ziel, gewicht, 1);
    for n in 1..=hoechstens {
        if n > 1 {
            letztes = baender_bestimmen(ziel, gewicht, n);
        }
        if letztes.fehler_db <= toleranz_db || letztes.baender.len() < n {
            return (n.min(letztes.baender.len().max(1)), letztes);
        }
    }
    (hoechstens, letztes)
}

/// Schritte 2 und 3 in einem: aus zwei Spektren die Bänder.
pub fn angleichen(eingang: &Kurve, referenz: &Kurve, anzahl: usize) -> (Differenz, Angleich) {
    let d = differenz(eingang, referenz);
    let a = baender_bestimmen(&d.kurve, Some(&d.gewicht), anzahl);
    (d, a)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glocke(f: f64, g: f64, q: f64) -> EqBand {
        EqBand { gain_db: g, q, ..EqBand::neu(0, f) }
    }

    fn regal(typ: EqTyp, f: f64, g: f64) -> EqBand {
        EqBand { typ, gain_db: g, q: soll::Q0, ..EqBand::neu(0, f) }
    }

    fn groesster_abstand(a: &Kurve, b: &Kurve) -> f64 {
        a.db.iter().zip(&b.db).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max)
    }

    #[test]
    fn raster_reicht_von_20_hz_bis_20_khz() {
        assert_eq!(raster_frequenz(0), 20.0);
        assert!((raster_frequenz(RASTER_PUNKTE - 1) - 20_480.0).abs() < 1e-6);
        let k = Kurve::aus(|f| f.log2());
        assert!((k.bei(1000.0) - 1000f64.log2()).abs() < 1e-9);
        assert_eq!(k.bei(1.0), k.db[0]);
        assert_eq!(k.bei(1e6), k.db[RASTER_PUNKTE - 1]);
    }

    #[test]
    fn eine_glocke_kommt_genau_zurueck() {
        for (f, g, q) in [(1000.0, 6.0, 1.0), (180.0, -9.0, 3.0), (6500.0, 12.0, 0.5), (70.0, -3.0, 8.0)] {
            let ziel = Kurve::aus_baendern(&[glocke(f, g, q)]);
            let a = baender_bestimmen(&ziel, None, 1);
            assert_eq!(a.baender.len(), 1);
            let b = &a.baender[0];
            assert_eq!(b.typ, EqTyp::Glocke);
            assert!((b.frequenz / f - 1.0).abs() < 1e-3 && (b.gain_db - g).abs() < 1e-3 && (b.q / q - 1.0).abs() < 1e-3, "{f} {g} {q}: {b:?}");
            assert!(a.fehler_db < 1e-3 && a.groesster_fehler_db < 1e-2, "{f}: {} / {}", a.fehler_db, a.groesster_fehler_db);
        }
    }

    #[test]
    fn bekannte_baender_kommen_zurueck() {
        // Tiefen-Shelf, drei Glocken, Höhen-Shelf: mit fünf Bändern liegt die Kurve wieder da
        let vorgabe = [regal(EqTyp::TiefenRegal, 120.0, 4.0), glocke(400.0, -5.0, 2.0), glocke(1500.0, 3.0, 1.0), glocke(4200.0, -7.0, 4.0), regal(EqTyp::HoehenRegal, 9000.0, 5.0)];
        let ziel = Kurve::aus_baendern(&vorgabe);
        let a = baender_bestimmen(&ziel, None, 5);
        let kurve = Kurve::aus_baendern(&a.baender);
        assert!(a.fehler_db < 0.05, "Restfehler {} dB", a.fehler_db);
        assert!(groesster_abstand(&ziel, &kurve) < 0.2, "größter Abstand {} dB", groesster_abstand(&ziel, &kurve));
        assert!((groesster_abstand(&ziel, &kurve) - a.groesster_fehler_db).abs() < 1e-9);
        // die klar getrennten Glocken stehen, wo sie waren
        for v in &vorgabe[1..4] {
            let b = a.baender.iter().min_by(|x, y| (x.frequenz / v.frequenz).ln().abs().total_cmp(&(y.frequenz / v.frequenz).ln().abs())).unwrap();
            assert!((b.frequenz / v.frequenz - 1.0).abs() < 0.03 && (b.gain_db - v.gain_db).abs() < 0.3, "{v:?} → {b:?}");
        }
        // Plätze 0 … n−1, nach Frequenz
        assert!(a.baender.windows(2).all(|w| w[0].frequenz <= w[1].frequenz && w[0].platz + 1 == w[1].platz));
        assert_eq!(a.baender[0].platz, 0);
    }

    #[test]
    fn mehr_baender_treffen_nie_schlechter_und_grenzen_halten() {
        // unruhige Kurve aus acht Bändern
        let vorgabe: Vec<EqBand> = (0..8).map(|i| glocke(60.0 * 2.2f64.powi(i), if i % 2 == 0 { 5.0 } else { -6.0 } + i as f64 * 0.4, 1.5 + 0.5 * i as f64)).collect();
        let ziel = Kurve::aus_baendern(&vorgabe);
        let mut vorher = f64::INFINITY;
        for n in 1..=EQ_BAENDER {
            let a = baender_bestimmen(&ziel, None, n);
            assert!(!a.baender.is_empty() && a.baender.len() <= n, "n = {n}: {} Bänder", a.baender.len());
            assert!(a.fehler_db <= vorher * 1.02 + 1e-6, "n = {n}: Fehler {} nach {vorher}", a.fehler_db);
            vorher = vorher.min(a.fehler_db);
            for b in &a.baender {
                assert!((FREQ_MIN..=FREQ_MAX).contains(&b.frequenz) && b.gain_db.abs() <= GAIN_GRENZE_DB && b.gain_db.abs() >= GAIN_MIN_DB, "{b:?}");
                assert!(b.typ != EqTyp::Glocke || (Q_MIN..=Q_MAX).contains(&b.q), "{b:?}");
                assert!(b.frequenz.is_finite() && b.gain_db.is_finite() && b.q.is_finite());
            }
            if n == 8 {
                assert!(a.fehler_db < 0.3, "acht Bänder für acht Bänder: {} dB", a.fehler_db);
            }
        }
        // 0 und mehr als 24 werden auf 1 … 24 begrenzt
        assert_eq!(baender_bestimmen(&ziel, None, 0).baender.len(), 1);
        assert!(baender_bestimmen(&ziel, None, 99).baender.len() <= EQ_BAENDER);
    }

    #[test]
    fn flache_kurve_braucht_kein_band_und_unsinn_schadet_nicht() {
        assert!(baender_bestimmen(&Kurve::flach(0.0), None, 6).baender.is_empty());
        let mut k = Kurve::aus_baendern(&[glocke(1000.0, 6.0, 1.0)]);
        k.db[10] = f64::NAN;
        k.db[11] = f64::INFINITY;
        let a = baender_bestimmen(&k, None, 3);
        assert!(a.fehler_db.is_finite() && a.baender.iter().all(|b| b.gain_db.is_finite() && b.frequenz.is_finite()));
        // Gewicht 0 blendet einen Bereich aus: die Glocke kommt trotz Störung darin zurück
        let mut gestoert = Kurve::aus_baendern(&[glocke(1000.0, 6.0, 1.0)]);
        let mut gewicht = vec![1.0; RASTER_PUNKTE];
        for i in 0..2 * RASTER_JE_OKTAVE {
            gestoert.db[i] = -25.0;
            gewicht[i] = 0.0;
        }
        let a = baender_bestimmen(&gestoert, Some(&gewicht), 1);
        assert!((a.baender[0].frequenz / 1000.0 - 1.0).abs() < 0.01 && (a.baender[0].gain_db - 6.0).abs() < 0.05, "{:?}", a.baender);
    }

    #[test]
    fn vorschlag_nimmt_die_kleinste_zahl_die_reicht() {
        let ziel = Kurve::aus_baendern(&[glocke(300.0, -6.0, 2.0), glocke(3000.0, 6.0, 2.0)]);
        let (n, a) = anzahl_vorschlagen(&ziel, None, 0.1, 12);
        assert_eq!(n, 2);
        assert!(a.fehler_db <= 0.1);
        // grobe Toleranz: ein Band weniger
        let (n, _) = anzahl_vorschlagen(&ziel, None, 3.0, 12);
        assert_eq!(n, 1);
        // unerreichbar: die Obergrenze
        let wild = Kurve::aus(|f| 6.0 * (f.ln() * 9.0).sin());
        let (n, _) = anzahl_vorschlagen(&wild, None, 1e-6, 4);
        assert_eq!(n, 4);
    }

    #[test]
    fn differenz_zieht_den_pegel_ab_und_gewichtet_das_rauschen_aus() {
        // Bezug = Eingang + Glocke + 7 dB lauter
        let eingang = Kurve::aus(|f| -20.0 - 3.0 * (f / 1000.0).log2());
        let form = Kurve::aus_baendern(&[glocke(2000.0, 8.0, 1.5)]);
        let referenz = Kurve { db: eingang.db.iter().zip(&form.db).map(|(e, d)| e + d + 7.0).collect() };
        let d = differenz(&eingang, &referenz);
        // abgezogen wird der Median: die 7 dB und der kleine Rest, den die Glocke an der
        // mittleren Stelle noch hat
        let mut sortiert = form.db.clone();
        sortiert.sort_by(f64::total_cmp);
        let mitte = sortiert[(RASTER_PUNKTE - 1) / 2];
        assert!(mitte < 0.2 && (d.versatz_db - 7.0 - mitte).abs() < 1e-9, "{} / {mitte}", d.versatz_db);
        assert!(d.gewicht.iter().all(|g| *g == 1.0));
        for i in 0..RASTER_PUNKTE {
            assert!((d.kurve.db[i] - (form.db[i] - mitte)).abs() < 1e-9);
        }
        assert_eq!(median(&[3.0, 1.0, 2.0], &[1.0, 1.0, 1.0]), 2.0);
        assert_eq!(median(&[3.0, 1.0, 2.0], &[0.0, 1.0, 0.0]), 1.0);
        assert_eq!(median(&[3.0], &[0.0]), 0.0);
        // und die Bänder dazu: die Glocke
        let (_, a) = angleichen(&eingang, &referenz, 2);
        let k = Kurve::aus_baendern(&a.baender);
        let groesster = (0..RASTER_PUNKTE).map(|i| (k.db[i] - d.kurve.db[i]).abs()).fold(0.0, f64::max);
        assert!(groesster < 0.3, "{groesster}");
        // Eingang ohne Höhen (60 dB unter der Spitze und tiefer): dort kein Gewicht, Linie 0
        let dumpf = Kurve::aus(|f| if f > 8000.0 { -120.0 } else { -20.0 });
        let d = differenz(&dumpf, &Kurve::flach(-20.0));
        let oben = RASTER_PUNKTE - 5;
        assert_eq!((d.gewicht[oben], d.kurve.db[oben]), (0.0, 0.0));
        assert_eq!(d.gewicht[10], 1.0);
    }

    #[test]
    fn mittelspektrum_eines_tons_und_von_rauschen() {
        let fs = 48_000.0;
        let n = 8192;
        // Ton genau auf einer Linie mit Spitze 0,5: −6 dB dort, sonst nichts
        let f = 341.0 * fs / n as f64;
        let ton: Vec<f32> = (0..96_000).map(|i| (0.5 * (std::f64::consts::TAU * f * i as f64 / fs).sin()) as f32).collect();
        let mut m = Mittelspektrum::neu(n, fs);
        assert_eq!(m.kurve(0.0).db[0], -200.0);
        for stueck in ton.chunks(777) {
            m.hinzufuegen(stueck);
        }
        assert_eq!(m.fenster_anzahl(), (96_000 - n as u64) / (n as u64 / 2) + 1);
        assert!((m.dauer_s() - 2.0).abs() < 0.2);
        assert!((10.0 * m.linie(341).log10() + 6.02).abs() < 0.01);
        assert!(m.kurve(0.0).bei(8000.0) < -100.0);
        // Stereo: gegenphasig löscht sich aus (Mono-Summe wie im Abgriff)
        let gegen: Vec<f32> = ton.iter().map(|v| -v).collect();
        let mut s = Mittelspektrum::neu(n, fs);
        s.hinzufuegen_stereo(&ton, &gegen);
        assert!(s.kurve(0.0).bei(f) < -150.0);
        // weißes Rauschen: nach dem Glätten flach
        let mut z = 0x2545_f491_4f6c_dd1du64;
        let rauschen: Vec<f32> = (0..20 * 48_000)
            .map(|_| {
                z ^= z << 13;
                z ^= z >> 7;
                z ^= z << 17;
                ((z >> 40) as f32 / (1u64 << 24) as f32 - 0.5) * 0.5
            })
            .collect();
        let mut r = Mittelspektrum::neu(n, fs);
        r.hinzufuegen(&rauschen);
        let k = r.kurve(GLAETTUNG_OKTAVEN);
        // ab 200 Hz (darunter mittelt die Glättung nur über ein, zwei Linien) bis 16 kHz
        let (von, bis) = (80, RASTER_PUNKTE - 9);
        let mittel = k.db[von..bis].iter().sum::<f64>() / (bis - von) as f64;
        let abweichung = k.db[von..bis].iter().map(|d| (d - mittel).abs()).fold(0.0, f64::max);
        assert!(abweichung < 0.7, "Rauschen: ±{abweichung} dB");
        // von vorn
        r.zuruecksetzen();
        assert_eq!(r.fenster_anzahl(), 0);
    }

    #[test]
    fn mittelspektrum_liest_aus_dem_abgriff_nur_das_neue() {
        let fs = 48_000.0;
        let a = Abgriff::neu();
        let mut m = Mittelspektrum::neu(1024, fs);
        let ton: Vec<f32> = (0..48_000).map(|i| (0.25 * (std::f64::consts::TAU * 3000.0 * i as f64 / fs).sin()) as f32).collect();
        a.schreiben(&ton[..500], &ton[..500]);
        // der erste Aufruf merkt sich nur den Stand
        assert_eq!(m.aufnehmen(&a), 0);
        assert_eq!(m.aufnehmen(&a), 0);
        for stueck in ton[500..].chunks(800) {
            a.schreiben(stueck, stueck);
            assert_eq!(m.aufnehmen(&a), stueck.len());
        }
        assert_eq!(m.fenster_anzahl(), (47_500 - 1024) / 512 + 1);
        // 3 kHz liegt genau auf einer Linie: ohne Glättung der Pegel des Tons
        assert!((10.0 * m.linie(64).log10() + 12.04).abs() < 0.05, "{}", 10.0 * m.linie(64).log10());
        // mehr als der Abgriff fasst: nur seine Länge
        let lang = vec![0.1f32; 2 * ABGRIFF_LAENGE];
        a.schreiben(&lang, &lang);
        assert_eq!(m.aufnehmen(&a), ABGRIFF_LAENGE);
    }
}
