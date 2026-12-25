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
//! 64, zusammen 320 Samples). Zur halben Abtastrate hin läuft die Korrektur weich auf 1 aus
//! (ein reelles Filter hat dort die Phase 0), mit dem Verlauf des Vorbilds
//! ([`NATUERLICH_AUSLAUF`]).
//! (A) Die Korrektur klammert Stellen aus, an denen das Vorbild unter −160 dB liegt, und ist
//! auf ±18 dB begrenzt. Bei der Steilwand folgt sie dem Verhältnis wie das Vorbild bis zu
//! einem Haltewert und hält ihn bis zur ersten Sperrnullstelle ([`STEILWAND_HALT_DB`]).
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
use crate::bausteine::filter::{Analog, Art, MAX_TEILE, STEILWAND, Satz, Vorgabe};
use osynth_modell::{EQ_BAENDER, EQ_LINEAR_BLOCK, EqAufloesung, EqKanal, eq_raten_faktor};
use std::f64::consts::PI;

/// Arbeitseinheiten je Takt (16 Samples) für den Kernbau; eine Einheit ist etwa ein
/// FFT-Schmetterling (wenige Nanosekunden).
pub const BUDGET: i64 = 4096;
/// Natürliche Phase: Blocklänge der Faltung
pub const NATUERLICH_BLOCK: usize = 64;
/// Natürliche Phase: halbe Länge des Korrekturkerns
pub const NATUERLICH_HALB: usize = 256;
/// Natürliche Phase: bis zu diesem Anteil der halben Abtastrate ist die Korrektur praktisch voll
/// (98 %) (M)
pub const NATUERLICH_BIS: f64 = 0.96;
/// Natürliche Phase: Zur halben Abtastrate hin läuft die Korrektur mit
/// `tanh(Abstand / (NATUERLICH_AUSLAUF · halbe Abtastrate))` auf 1 aus (400 Hz bei 48 kHz).
/// (M) So verläuft die Korrektur des Vorbilds (Phase bei 48 kHz, Anteil des vollen Werts:
/// 0,77 bei 23,6 kHz, 0,45 bei 23,8 kHz, 0,24 bei 23,9 kHz, 0,12 bei 23,95 kHz). Der erste Bau
/// blendete mit einem Kosinus zwischen 0,96 und 1,0 aus; dessen Kanten gaben dem Kern ein
/// Vorschwingen 16 bis 64 Samples vor der Mitte (−45 statt −63 dB).
pub const NATUERLICH_AUSLAUF: f64 = 1.0 / 60.0;
/// Steilwand in der natürlichen Phase: Bis zu diesem Betrag in dB folgt die Korrektur dem
/// Verhältnis „analoges Vorbild durch digitales Filter“, als (Bandfrequenz durch halbe
/// Abtastrate, dB), dazwischen geradlinig. Darüber hält sie ihren Wert bis zur ersten
/// Sperrnullstelle des digitalen Filters und läuft dann aus ([`STEILWAND_AUSLAUF`]).
///
/// Warum: Die Nullstellen des digitalen Filters liegen fest, eine endliche Korrektur verschiebt
/// sie nicht. Kurz vor der ersten wächst das Verhältnis über alle Grenzen; das Vorbild folgt
/// ihm deshalb nur ein Stück und hält dann Betrag und Phase fest. Aus dem Vergleich seiner
/// natürlichen Phase mit seinem Filter ohne Latenz (M): Haltewert 17,1 dB (8 kHz bei 44,1 kHz),
/// 16,5 dB (10 kHz), 31,4 dB (14 kHz), 32,55 dB (18 kHz), 34,2 dB (20 kHz, je bei 48 kHz).
/// (A) Der Verlauf zwischen den Stützstellen und unter 0,36; beim Vorbild sitzt der Haltepunkt
/// auf einem Raster von 1/512 der Abtastrate, sein Haltewert springt deshalb beim Durchfahren
/// der Eckfrequenz um einige dB. Hier verläuft er stetig.
pub const STEILWAND_HALT_DB: [(f64, f64); 7] = [(0.0, 17.1), (0.363, 17.1), (0.417, 16.5), (0.583, 31.4), (0.75, 32.55), (0.833, 34.2), (1.0, 34.2)];
/// Steilwand in der natürlichen Phase: Hinter der ersten Sperrnullstelle läuft die Korrektur
/// über dieses Vielfache der Strecke „Haltepunkt bis Nullstelle“ auf 1 aus. (A) Das Vorbild
/// hält weiter und hebt damit seinen Sperrbereich auf −56 … −59 dB; hier bleibt er tiefer.
pub const STEILWAND_AUSLAUF: f64 = 0.7;
/// Natürliche Phase mit Bändern auf Links/Rechts **und** auf Mitte/Seite (in der Beschreibung
/// von `Phase::stelle` „gemischt“). Solche Bänder vertauschen nicht. Die genaue Korrektur wäre
/// `C = A_n ⋯ A_1 · D_1⁻¹ ⋯ D_n⁻¹` (A analog, D digital, in der Reihenfolge der Plätze), anders
/// geschrieben `C_i = K_i · D_i · C_(i−1) · D_i⁻¹` mit der Korrektur `K_i = A_i · D_i⁻¹` des
/// einzelnen Bands: Die Korrektur der Bänder davor wird durch jedes Band hindurchgetragen.
///
/// Das verlangt, die Dämpfung jedes Bands auf seinem Kanalweg als Verstärkung zurückzunehmen
/// (ein Tiefpass nur auf der Seite: Faktor 1e9 im Sperrbereich), und der kurze Kern gibt so
/// etwas nicht wieder: Der Ausgang wurde mit 12 Bändern rund 60 dB, mit 24 Bändern rund 120 dB
/// zu laut (Befund aus Paket Q2). Auch das einfache Produkt der `K_i` ist dort nicht harmlos:
/// Die Korrektur eines Bands darf in seinem Sperrbereich verstärken, weil das Band dort selbst
/// dämpft; ein späteres Band auf einem anderen Kanalweg bringt aber ungedämpftes Signal vom
/// anderen Kanal dazu.
///
/// Deshalb gilt mit gemischten Kanalwegen:
///
/// * Die Korrektur jedes Bands **verstärkt nie**: Ihr Betrag ist auf 1 begrenzt, die Phase
///   bleibt.
/// * Hindurchgetragen wird mit der Phase des Bands; sein Betrag **dämpft** die beiden
///   Nebenglieder (Übersprechen zwischen seinem Kanalweg und dem anderen) mit
///   `min(|d|, 1/|d|)`, statt eines davon zu verstärken.
///
/// Beides sind Abbildungen mit Norm ≤ 1 (die zweite ist ein Schur-Produkt mit einer positiv
/// semidefiniten Matrix mit Einsen auf der Diagonale), also auch ihre Verkettung: Die Leistung
/// beider Kanäle zusammen kann in der natürlichen Phase bei keiner Frequenz größer sein als
/// ohne Latenz. Der Preis: Mit gemischten Kanalwegen ist die natürliche Phase nur noch
/// genähert das analoge Vorbild. Wo die Bänder auf einer Familie von Kanalwegen bleiben
/// (Stereo mit Links/Rechts oder Stereo mit Mitte/Seite), vertauschen sie, und die Korrektur
/// ist wie bisher das genaue Produkt.
pub const NATUERLICH_NIE_LAUTER: f64 = 1.0;
/// Natürliche Phase: größter Betrag der Korrektur aller Bänder zusammen (40 dB). Die Korrektur
/// eines Bands ist begrenzt (18 dB, Steilwand bis 34 dB); das Produkt vieler Bänder wäre es
/// ohne diese Grenze nicht.
pub const NATUERLICH_GRENZE: f64 = 100.0;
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
    /// Steilwand in der natürlichen Phase: wo die Korrektur anhält
    halt: Option<Halt>,
}

/// Haltepunkt der Korrektur einer Steilwand ([`STEILWAND_HALT_DB`]).
#[derive(Clone, Copy)]
struct Halt {
    /// Tiefpass (der Sperrbereich liegt über dem Haltepunkt) oder Hochpass (darunter)
    tief: bool,
    /// Haltepunkt in Hz und tan(ω/2) dort
    f: f64,
    tan: f64,
    /// erste Sperrnullstelle des digitalen Filters in Hz
    null: f64,
}

/// Haltewert der Korrektur einer Steilwand in dB; `anteil` = Bandfrequenz durch halbe Abtastrate.
pub fn steilwand_halt_db(anteil: f64) -> f64 {
    let t = &STEILWAND_HALT_DB;
    let x = if anteil.is_finite() { anteil.clamp(0.0, 1.0) } else { 0.0 };
    for i in 1..t.len() {
        if x <= t[i].0 {
            return t[i - 1].1 + (t[i].1 - t[i - 1].1) * (x - t[i - 1].0) / (t[i].0 - t[i - 1].0);
        }
    }
    t[t.len() - 1].1
}

const ANALOG_LEER: Analog = Analog { ordnung: 2, zaehler: [1.0, 1.0, 1.0], nenner: [1.0, 1.0], nullen_dc: 0, kerbe: false, allpass: false, bilinear: false };

impl Bild {
    const LEER: Bild = Bild { kanal: EqKanal::Stereo, f0: 1000.0, n: 0, umgekehrt: false, teile: [ANALOG_LEER; MAX_TEILE], satz: Satz::DURCHLASS, halt: None };

    /// `natuerlich`: die Abtastrate, wenn der Kern die natürliche Phase korrigiert.
    fn neu(v: &Vorgabe, kanal: EqKanal, satz: &Satz, natuerlich: Option<f64>) -> Bild {
        let mut teile = [ANALOG_LEER; MAX_TEILE];
        let (n, umgekehrt) = v.analog(false, &mut teile);
        let mut bild = Bild { kanal, f0: if v.frequenz.is_finite() { v.frequenz.clamp(0.1, 1.0e6) } else { 1000.0 }, n, umgekehrt, teile, satz: *satz, halt: None };
        // Steilwand: Ihre Teilfilter sind bilinear gebaut
        if let Some(abtastrate) = natuerlich
            && n > 0
            && teile[0].bilinear
            && matches!(v.art, Art::Tiefpass | Art::Hochpass)
        {
            bild.halt = bild.halt_suchen(v.art == Art::Tiefpass, abtastrate);
        }
        bild
    }

    /// Analoges Vorbild und digitale Abschnitte bei `f` Hz (`tan` = tan(ω/2)), wie sie sind.
    #[inline]
    fn roh(&self, f: f64, tan: f64) -> ((f64, f64), (f64, f64)) {
        let u = f / self.f0;
        let (mut ar, mut ai) = (1.0, 0.0);
        for a in &self.teile[..self.n] {
            let h = a.antwort(u);
            (ar, ai) = (ar * h.re - ai * h.im, ar * h.im + ai * h.re);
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
        ((ar, ai), (dr, di))
    }

    /// Wo erreicht das Verhältnis „analog durch digital“ auf der Flanke den Haltewert?
    fn halt_suchen(&self, tief: bool, abtastrate: f64) -> Option<Halt> {
        let ny = 0.5 * abtastrate;
        if !(self.f0 > 0.0 && self.f0 < 0.999 * ny) {
            return None;
        }
        let grenze = steilwand_halt_db(self.f0 / ny);
        // erste Sperrnullstelle des bilinear gebauten Filters
        let nullstelle = STEILWAND.iter().map(|t| t.2).fold(f64::INFINITY, f64::min);
        let ecke = (PI * self.f0 / abtastrate).tan();
        let null = abtastrate / PI * (if tief { ecke * nullstelle } else { ecke / nullstelle }).atan();
        let unter = |f: f64| {
            let ((ar, ai), (dr, di)) = self.roh(f, (PI * f / abtastrate).tan());
            let (a2, d2) = (ar * ar + ai * ai, dr * dr + di * di);
            d2 > 0.0 && 10.0 * (a2 / d2).log10() < grenze
        };
        // von der Bandfrequenz zur Nullstelle hin: dort wächst das Verhältnis über alle Grenzen
        const SCHRITTE: usize = 64;
        let (mut innen, mut aussen) = (self.f0, null);
        for i in 1..SCHRITTE {
            let f = self.f0 + (null - self.f0) * i as f64 / SCHRITTE as f64;
            if unter(f) {
                innen = f;
            } else {
                aussen = f;
                break;
            }
        }
        for _ in 0..40 {
            let mitte = 0.5 * (innen + aussen);
            if unter(mitte) {
                innen = mitte;
            } else {
                aussen = mitte;
            }
        }
        Some(Halt { tief, f: innen, tan: (PI * innen / abtastrate).tan(), null })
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
        let (mut f, mut tan, mut gewicht) = (f, tan, gewicht);
        // (A) Korrektur auf ±18 dB begrenzt; bei der Steilwand begrenzt der Haltewert
        let (mut grenze, mut grenze_neper) = (63.0, 2.07);
        if let Some(h) = &self.halt {
            (grenze, grenze_neper) = (1.0e4, 4.61);
            if h.tief && f > h.f {
                // Tiefpass über dem Haltepunkt: Wert halten, hinter der ersten Nullstelle auslaufen
                if f > h.null {
                    let breite = STEILWAND_AUSLAUF * (h.null - h.f);
                    if !(f - h.null < breite) {
                        return EINS;
                    }
                    gewicht *= 0.5 * (1.0 + (PI * (f - h.null) / breite).cos());
                }
                (f, tan) = (h.f, h.tan);
            } else if !h.tief && f < h.f {
                // (M) Hochpass unter dem Haltepunkt: Dort korrigiert das Vorbild gar nicht mehr
                // (seine Flanke fällt ab da wie die des digitalen Filters).
                return EINS;
            }
        }
        let ((mut ar, mut ai), (dr, di)) = self.roh(f, tan);
        if self.umgekehrt {
            let a2 = ar * ar + ai * ai;
            if !(a2 > 1e-300) {
                return EINS;
            }
            (ar, ai) = (ar / a2, -ai / a2);
        }
        let a2 = ar * ar + ai * ai;
        let d2 = dr * dr + di * di;
        // (A) wo das Vorbild unter −160 dB liegt (tief im Sperrbereich, in einer Kerbe), gibt es
        // nichts zu korrigieren; bis −120 dB setzt die Korrektur weich ein
        if !(a2 > 1e-16 && d2 > 1e-300 && a2.is_finite() && d2.is_finite()) {
            return EINS;
        }
        let g = gewicht * ((a2 * 1e16).log10() / 4.0).clamp(0.0, 1.0);
        let c2 = a2 / d2;
        if g >= 1.0 && c2 < grenze && c2 > 1.0 / grenze {
            return ((ar, ai), (dr / d2, -di / d2));
        }
        // als Betrag (in Neper) und Winkel ausblenden und begrenzen
        let neper = (0.5 * c2.ln()).clamp(-grenze_neper, grenze_neper) - 0.5 * c2.ln();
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
    /// Bänder auf Links/Rechts und auf Mitte/Seite zugleich ([`NATUERLICH_NIE_LAUTER`])
    gemischt: bool,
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
            gemischt: false,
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

    /// Ruht der Kernbau und passt der aktive Kern exakt zu `stand`?
    #[inline]
    pub fn stille_bereit(&self, stand: u64) -> bool {
        !self.baut() && self.stand_fertig == Some(stand)
    }

    pub fn kern_laenge(&self) -> usize {
        self.faltung.kern_laenge()
    }

    pub fn leise_leeren(&mut self) {
        self.faltung.leise_leeren();
    }

    #[inline]
    pub fn vorruecken_stille(&mut self, n: usize) {
        self.faltung.vorruecken_stille(n);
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
            let bild = Bild::neu(&v, kanal, b.satz(), self.natuerlich.then_some(self.abtastrate));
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
        self.gemischt = seite && einzeln;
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
            ((1.0 - f / ny).max(0.0) / NATUERLICH_AUSLAUF).tanh()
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
        if self.natuerlich && self.gemischt {
            // Bänder auf Links/Rechts **und** auf Mitte/Seite: Ihre Matrizen vertauschen nicht.
            // Siehe [`NATUERLICH_NIE_LAUTER`]: Die Korrektur jedes Bands verstärkt hier nie,
            // und die der Bänder davor wird gedämpft hindurchgetragen.
            for i in 0..EQ_BAENDER {
                if !self.belegt[i] {
                    continue;
                }
                let b = &self.bilder[i];
                let (a, kehr) = b.paar(f, self.tan[k], gewicht);
                if b.kanal != EqKanal::Stereo {
                    // Hindurchtragen: In der Basis des Bands (sein Kanalweg, der andere) ist
                    // D · C · D⁻¹ die Matrix C mit dem einen Nebenglied mal d, dem anderen durch
                    // d (d = Antwort des digitalen Bands, hier ohne Auslauf und Grenzen der
                    // Korrektur). Die Phase von d bleibt; der Betrag dämpft **beide**
                    // Nebenglieder mit min(|d|, 1/|d|).
                    let (_, d) = b.roh(f, self.tan[k]);
                    let betrag = d.0.hypot(d.1);
                    let t = if betrag.is_finite() && betrag > 1e-150 {
                        let rho = betrag.min(1.0 / betrag);
                        (d.0 / betrag * rho, d.1 / betrag * rho)
                    } else {
                        (0.0, 0.0)
                    };
                    let tk = (t.0, -t.1);
                    let halb = |a: (f64, f64), b: (f64, f64), c: (f64, f64), d: (f64, f64), vb: f64, vc: f64, vd: f64| {
                        (0.5 * (a.0 + vb * b.0 + vc * c.0 + vd * d.0), 0.5 * (a.1 + vb * b.1 + vc * c.1 + vd * d.1))
                    };
                    match b.kanal {
                        EqKanal::Links => (m[0][1], m[1][0]) = (mal(m[0][1], t), mal(m[1][0], tk)),
                        EqKanal::Rechts => (m[0][1], m[1][0]) = (mal(m[0][1], tk), mal(m[1][0], t)),
                        _ => {
                            // in die Basis Mitte/Seite und zurück
                            let (a, b01, c10, d) = (m[0][0], m[0][1], m[1][0], m[1][1]);
                            let mm = halb(a, b01, c10, d, 1.0, 1.0, 1.0);
                            let mut ms = halb(a, b01, c10, d, -1.0, 1.0, -1.0);
                            let mut sm = halb(a, b01, c10, d, 1.0, -1.0, -1.0);
                            let ss = halb(a, b01, c10, d, -1.0, -1.0, 1.0);
                            (ms, sm) = if b.kanal == EqKanal::Mitte { (mal(ms, t), mal(sm, tk)) } else { (mal(ms, tk), mal(sm, t)) };
                            m[0][0] = halb(mm, ms, sm, ss, 1.0, 1.0, 1.0);
                            m[0][1] = halb(mm, ms, sm, ss, -1.0, 1.0, -1.0);
                            m[1][0] = halb(mm, ms, sm, ss, 1.0, -1.0, -1.0);
                            m[1][1] = halb(mm, ms, sm, ss, -1.0, -1.0, 1.0);
                        }
                    }
                }
                let c = mal(a, kehr);
                let betrag = c.0.hypot(c.1);
                if !betrag.is_finite() {
                    continue;
                }
                links(&mut m, b.kanal, if betrag > NATUERLICH_NIE_LAUTER { (c.0 * NATUERLICH_NIE_LAUTER / betrag, c.1 * NATUERLICH_NIE_LAUTER / betrag) } else { c });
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
        if self.natuerlich {
            // Die Korrektur als Ganzes bleibt begrenzt, gleich wie viele Bänder zusammenkommen
            let groesster = m.iter().flatten().fold(0.0f64, |g, w| g.max(w.0.hypot(w.1)));
            if !groesster.is_finite() {
                m = [[(1.0, 0.0), (0.0, 0.0)], [(0.0, 0.0), (1.0, 0.0)]];
            } else if groesster > NATUERLICH_GRENZE {
                let s = NATUERLICH_GRENZE / groesster;
                for w in m.iter_mut().flatten() {
                    *w = (w.0 * s, w.1 * s);
                }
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
