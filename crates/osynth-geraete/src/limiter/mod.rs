//! OSYNTH Limiter (OSY-60): Brickwall-Limiter für Summe, Gruppen und Spuren mit acht Stilen,
//! True-Peak-Deckel, Überabtastung bis 32×, Lautheitsmessung, Dither mit Rauschformung.
//!
//! Vorbild für Verhalten und Umfang ist FabFilter Pro-L 2; was es kann, stammt aus seinem
//! Handbuch und aus Messungen am Messplatz (`docs/messungen/messplatz/l-limiter/`), nichts aus
//! Plugin-Dateien. Namen und Rechenwege sind eigene.
//!
//! ## Signalfluss
//!
//! ```text
//! Eingang ─ DC-Filter ─ Verstärkung ─┬─ [hoch N×] ─ Verzögerung ─ × g ─ [runter] ─ Wachstufe ─ Deckel ─ Dither ─┬─ Ausgang
//!                                    │                             ▲                                            │
//!        (oder Sidechain) Schlüssel ─┴─ Spitze ─┬─ Transientenstufe ┤ g = min(beide)          1:1 / Differenz ──┘
//!                                               └─ Hüllstufe ───────┘
//! ```
//!
//! **1:1 Abhören** setzt den Ausgang auf den Kehrwert der Verstärkung statt auf den Deckel
//! (wie das Vorbild, gemessen): Leises kommt so laut heraus, wie es hineinging. **Differenz
//! abhören** gibt aus, was fehlt: `Eingang − Ausgang / Verstärkung`. Die Anzeige zeigt in
//! beiden Fällen weiter den Pegel mit dem eingestellten Deckel.
//!
//! ```text
//! ```
//!
//! * **Spitze** (Basisrate): Betrag des Schlüssels, bei True Peak auch die Punkte zwischen den
//!   Samples ([`spitzen::Hauptspitze`]: liest einen Ton unabhängig von der Lage der Samples
//!   gleich; den Maßstab BS.1770-4 Anhang 2 setzt die Wachstufe durch). In den vier klirrarmen
//!   Stilen füllt zusätzlich die Hüllkurve des Tieftonanteils ([`Phasenteiler`] hinter einem
//!   Tiefpass bei 700 Hz), begrenzt auf die Spitze der letzten 30 ms, die Lücken zwischen den
//!   Halbwellen eines tiefen Tons; Töne darüber hält die Transientenstufe selbst.
//! * **Transientenstufe** (hohe Rate): hält die Anforderung über die Vorausschau fest
//!   (gleitendes Maximum) und fährt die Verstärkung mit einem Dreieckfenster dorthin. Bei
//!   jedem Sample der hohen Rate gilt danach `|Signal · g| ≤ Deckel` (Test
//!   `transientenstufe_haelt_den_deckel_an_jedem_sample`). Vorausschau 0 ist hartes Abschneiden.
//! * **Hüllstufe** (Basisrate): bis zu drei Folger mit Attack, Haltezeit und Release
//!   ([`huellstufe`]). Sie bestimmt, wie viel der Minderung über die einzelne Spitze hinaus
//!   stehen bleibt. Beide Stufen wirken über das Minimum ihrer Verstärkungen, nie doppelt.
//! * **Überabtastung**: linearphasige Halbband-Kaskade ([`KaskadeHoch`], [`KaskadeRunter`]).
//!   Erkennung und Verstärkung laufen bei der hohen Rate; was die schnelle Regelung an
//!   Seitenbändern über der halben Basisrate erzeugt, entfernt das Filter beim Heruntertasten,
//!   statt dass es zurückfaltet.
//! * **Wachstufe** ([`wache::Wache`]): setzt den Deckel am fertigen Signal durch (Samples, bei
//!   True Peak auch dazwischen), weil das Heruntertasten überschwingt.
//! * **Dither** ([`dither`]): rundet auf 16 bis 24 Bit mit TPDF-Rauschen und Rauschformung.
//!   Sein größter Fehler ist vorher vom Deckel abgezogen.
//!
//! ## Latenz
//! Fest [`latenz_samples`] bei einer Abtastrate, **unabhängig von jeder Einstellung**:
//! 5 ms Vorausschau der Transientenstufe + 8 Samples Spitzenerkennung + Laufzeit der
//! Überabtastung (bei 32×, aufgefüllt) + Wachstufe. Bei 48 kHz sind das 412 Samples (8,6 ms).
//! Kein Regler und kein Schalter ändert sie, der Graph der Engine muss also nie neu gebaut
//! werden. Das Vorbild meldet je nach Stil 496 bis 3142 Samples: Die vier klirrarmen Stile
//! brauchen dort 60 ms; hier liefert der Phasenteiler die Hüllkurve ohne Vorausschau.
//!
//! ## Kennzeichnung nach `AGENTS.md`
//! (B) belegt, (M) gemessen, (A) angenommen: steht an den Bausteinen und in [`stil`].
pub mod anzeige;
pub mod dither;
pub mod huellstufe;
pub mod lautheit;
pub mod nachbetonung;
pub mod spaltensumme;
pub mod spitzen;
pub mod stil;
pub mod wache;

pub use anzeige::{LimiterAnzeige, VERLAUF_PUNKTE, Verlauf, VerlaufPunkt};

use crate::bausteine::denormal::Schutz;
use crate::bausteine::fenster::Dreieck;
use crate::bausteine::glaettung::{Rampe, db_zu_faktor};
use crate::bausteine::huellkurve::{GleitMaximum, db};
use crate::bausteine::phasenteiler::Phasenteiler;
use crate::bausteine::ueberabtastung::{KASKADE_FAKTOR, KASKADE_STUFEN, KaskadeHoch, KaskadeRunter, kaskade_latenz, kaskade_laufzeit_hoch, kaskade_laufzeit_oben};
use crate::{Anzeige, Geraet};
use dither::Dither;
use huellstufe::Huellstufe;
use lautheit::Lautheitsmesser;
use nachbetonung::Nachbetonung;
use osynth_modell::{LimiterDither, LimiterDitherForm, LimiterEinstellung, LimiterStil, LimiterUeberabtastung, limiter_param};
use spitzen::{Hauptspitze, VERZUG_HAUPT as VERZUG};
use std::f64::consts::PI;
use std::sync::atomic::Ordering;
use stil::StilProfil;
use wache::{Wachart, Wache};

/// Größte Vorausschau der Transientenstufe in ms (Ende des Lookahead-Reglers)
pub const LOOKAHEAD_MAX_MS: f64 = 5.0;
/// Grenzfrequenz des DC-Filters, 1. Ordnung (M: am Vorbild gemessen, OSY-87)
const DC_HZ: f64 = 1.46;
/// Dauer, in der Verstärkung, Deckel und Schalter gleiten
const RAMPE_S: f64 = 0.010;
/// Fenster, über das der Hüllkurven-Detektor die letzte Spitze hält, in Sekunden
const SPITZE_HALTEN_S: f64 = 0.030;
/// Untere Grenze des Hüllkurven-Detektors in Hz
const HUELLKURVE_AB_HZ: f64 = 40.0;
/// Obere Grenze: Der Detektor sieht nur den Anteil des Schlüssels darunter (Tiefpass 4.
/// Ordnung). Bis etwa 450 Hz bleibt er damit auf 3 % genau (so viel gleicht
/// [`HUELLKURVE_RAND`] aus); darüber ist die Halbwelle kürzer als 1,2 ms, und die
/// Transientenstufe hält selbst. Die Hüllkurve des ganzen Signals hielte bei dichter Musik
/// die Minderung fast dauernd fest (gemessen: 0,4 LU leiser).
const HUELLKURVE_BIS_HZ: f64 = 700.0;
/// Die Hüllkurve zählt um diesen Faktor höher (0,26 dB). Ihre kleine Welligkeit (Fehler der
/// 90°, bei tiefen Tönen am größten) liegt damit über der gehaltenen Spitze, und die Lücke
/// zwischen zwei Halbwellen wird mit einem **konstanten** Wert gefüllt.
const HUELLKURVE_RAND: f64 = 1.03;
/// Ziel der Begrenzung bezogen auf den Deckel: 0,00002 dB darunter. Der Ausgang ist 32 Bit
/// Gleitkomma; sein Runden und das Rechnen eines Messgeräts (zwölf Produkte je Punkt) streuen
/// um einige 10⁻⁷. Mit diesem Abstand liest ein Messgerät nach BS.1770-4 nie über dem Deckel.
const ZIEL_RAND: f64 = 1.0 - 2.0e-6;
/// Die Punkte zwischen den Samples des Dither-Rauschens liegen höchstens um diesen Faktor über
/// seinen Samples (Summe der Beträge der stärksten Phase aus BS.1770-4 Anhang 2).
const DITHER_ZWISCHEN: f64 = 2.2;

fn la_max_samples(fs: f64) -> usize {
    (LOOKAHEAD_MAX_MS * 0.001 * fs).ceil() as usize
}

/// Gemeldete Latenz des Limiters in Samples bei dieser Abtastrate. Hängt von keiner Einstellung ab.
pub fn latenz_samples(abtastrate: f64) -> usize {
    let fs = abtastrate.max(1000.0);
    la_max_samples(fs) + VERZUG + kaskade_latenz(KASKADE_STUFEN, fs) + Wache::LATENZ
}

/// 1.-Ordnung-TPT-Hochpass für das DC-Filter (B: Zavalishin, „The Art of VA Filter Design“).
#[derive(Clone, Copy, Default)]
struct DcHp {
    s: f64,
}

impl DcHp {
    #[inline]
    fn schritt(&mut self, x: f64, g_norm: f64) -> f64 {
        let v = (x - self.s) * g_norm;
        let lp = v + self.s;
        self.s = lp + v;
        if !self.s.is_finite() {
            self.s = 0.0;
            return 0.0;
        }
        x - lp
    }
}

/// Biquad in transponierter Direktform II (für den Tiefpass vor dem Hüllkurven-Detektor).
#[derive(Clone, Copy, Default)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}

impl Biquad {
    /// Tiefpass 2. Ordnung (B: Bristow-Johnson, „Audio EQ Cookbook“)
    fn tiefpass(hz: f64, q: f64, fs: f64) -> Biquad {
        let w = 2.0 * PI * (hz / fs).min(0.45);
        let alpha = w.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        let c = w.cos();
        Biquad { b: [(1.0 - c) / 2.0 / a0, (1.0 - c) / a0, (1.0 - c) / 2.0 / a0], a: [-2.0 * c / a0, (1.0 - alpha) / a0], z: [0.0; 2] }
    }

    #[inline]
    fn schritt(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// Einfacher Ring fester Länge für eine Verzögerung.
struct Ring {
    d: Box<[f64]>,
    pos: usize,
}

impl Ring {
    fn neu(lang: usize) -> Ring {
        Ring { d: vec![0.0; lang.max(1)].into_boxed_slice(), pos: 0 }
    }

    /// `x` schreiben (wird der jüngste Wert, Verzögerung 0).
    #[inline]
    fn schreiben(&mut self, x: f64) {
        self.pos += 1;
        if self.pos == self.d.len() {
            self.pos = 0;
        }
        self.d[self.pos] = x;
    }

    /// Wert, der `verzug` Schritte zurückliegt (0 = der jüngste). `verzug < Länge`.
    #[inline]
    fn alt(&self, verzug: usize) -> f64 {
        let lang = self.d.len();
        let i = self.pos + lang - verzug;
        self.d[if i >= lang { i - lang } else { i }]
    }

    fn fuellen(&mut self, v: f64) {
        self.d.fill(v);
    }
}

/// Lage der Abgriffe für einen Faktor der Überabtastung (alles ganze Zahlen, einmal gerechnet).
#[derive(Clone, Copy, Debug, Default)]
struct Lage {
    /// Stufen der Kaskade (0 = keine Überabtastung), Faktor `n = 2^stufen`
    stufen: usize,
    n: usize,
    /// Verzögerung des Signals im Ring der hohen Rate bis zur Verstärkung
    abgriff: usize,
    /// Verzögerung der Anforderung der Basisrate bis zum Detektor, ohne Vorausschau
    anf_verzug: usize,
    /// Verzögerung der Hüllstufe: ganze Samples der Basisrate und Bruchteil
    huell_verzug: usize,
    huell_bruch: f64,
}

/// Der Limiter. Siehe die Doku des Moduls.
pub struct Limiter {
    sr: f64,
    latenz: usize,
    la_max: usize,
    lagen: [Lage; KASKADE_STUFEN + 1],
    // Gleitwerte
    gain: Rampe,
    deckel: Rampe,
    einheit_mix: Rampe,
    differenz_mix: Rampe,
    dc_mix: Rampe,
    link_trans: Rampe,
    link_rel: Rampe,
    // Einstellungen
    stil: LimiterStil,
    profil: StilProfil,
    lookahead_ms: f64,
    attack_ms: f64,
    release_ms: f64,
    ueber: LimiterUeberabtastung,
    true_peak: bool,
    dither: LimiterDither,
    dither_form: LimiterDitherForm,
    einheit_an: bool,
    differenz_an: bool,
    sidechain_an: bool,
    gain_db_soll: f64,
    deckel_db_soll: f64,
    /// Koeffizienten und Fenster müssen neu gerechnet werden
    neu_rechnen: bool,
    /// Faktor der Überabtastung, mit dem die Zustände gerade laufen
    stufen_aktiv: usize,
    /// So viel höher als sie sind liest BS.1770-4 Anhang 2 tiefe Töne ([`spitzen::anhang2_tief`]).
    /// Die Hauptstufe rechnet das bei True Peak mit ein: Sonst müsste die Wachstufe jeden
    /// tiefen Ton um 0,014 dB nachregeln, und was davon im Takt der Halbwellen schwankt, ist
    /// Klirr (gemessen: −99 dB bei 50 Hz in den klirrarmen Stilen).
    anhang2_tief: f64,
    // DC-Filter (Signal und Sidechain)
    dc_g: f64,
    dc: [DcHp; 2],
    dc_sc: [DcHp; 2],
    // Spitze des Schlüssels bei der Basisrate
    spitze: [Hauptspitze; 2],
    /// Tiefpass 4. Ordnung bei [`HUELLKURVE_BIS_HZ`] vor dem Hüllkurven-Detektor
    tief: [[Biquad; 2]; 2],
    phasen: [Phasenteiler; 2],
    /// Hüllkurve, um VERZUG verzögert (zeitgleich mit der Spitze)
    huell_ring: [Ring; 2],
    spitze_halten: [GleitMaximum; 2],
    /// Anforderung der Basisrate (Minderung 0…1) für die Transientenstufe
    anf_ring: [Ring; 2],
    // Hüllstufe
    huell_halten: [GleitMaximum; 2],
    huell: Huellstufe,
    /// Verstärkung der Hüllstufe (linear), zeitgleich mit der Spitze
    huell_ring_g: [Ring; 2],
    /// Nachbetonung (Stil Druckvoll): Anhebung vor dem Limiter, als Faktor für das nächste Sample
    nach: Nachbetonung,
    nach_faktor: [f64; 2],
    // Überabtastung
    hoch: [KaskadeHoch; 2],
    runter: [KaskadeRunter; 2],
    hoch_sc: [KaskadeHoch; 2],
    // hohe Rate: Signal und Schlüssel
    oben: [Ring; 2],
    oben_sc: [Ring; 2],
    trans_halten: [GleitMaximum; 2],
    trans_glatt: [Dreieck; 2],
    // Wachstufe
    wache: [Wache; 2],
    // Eingang nach der Verstärkung, um die Latenz verzögert (Differenz abhören, Anzeige)
    ein_ring: [Ring; 2],
    /// größter Betrag beider Kanäle vor der Verstärkung, ebenso verzögert (Anzeige)
    roh_ring: Ring,
    // Dither
    dither_z: [Dither; 2],
    // Messung
    lautheit: Lautheitsmesser,
    ruecksetz_gesehen: u32,
    wahre_spitze_hoechst: f64,
    spitze_hoechst: f64,
    minderung_hoechst: f64,
    // Verlauf: neuer Ring (400 Punkte je Sekunde) und alter (60 je Sekunde)
    eimer_laenge: usize,
    eimer_zaehler: usize,
    eimer: [f32; 3],
    eimer_roh: f32,
    alt_eimer_laenge: usize,
    alt_eimer_zaehler: usize,
    alt_eimer: [f32; 3],
}

impl Limiter {
    pub fn neu(abtastrate: f64, _max_block: usize) -> Self {
        let sr = abtastrate.max(1000.0);
        let la_max = la_max_samples(sr);
        let e_os = kaskade_latenz(KASKADE_STUFEN, sr);
        let rahmen = la_max + VERZUG + e_os;
        let latenz = rahmen + Wache::LATENZ;
        debug_assert_eq!(latenz, latenz_samples(sr));
        let d = LimiterEinstellung::default();
        let g = (PI * DC_HZ / sr).tan();
        // Lage der Abgriffe je Faktor
        let mut lagen = [Lage::default(); KASKADE_STUFEN + 1];
        for (stufen, lage) in lagen.iter_mut().enumerate() {
            let n = 1usize << stufen;
            let rund = kaskade_laufzeit_oben(stufen, sr);
            let hoch = kaskade_laufzeit_hoch(stufen, sr);
            // Signal: hoch (hoch Samples) + Ring (abgriff) + runter (rund − hoch) = n · rahmen
            let abgriff = n * rahmen - rund;
            // Weg vom Eingang bis zur Verstärkung in Samples der hohen Rate
            let weg = hoch + abgriff;
            // Anforderung der Basisrate: gilt für das Stück ab dem Sample, das VERZUG zurückliegt.
            // Der Detektor sitzt (ohne Vorausschau) am Abgriff; aufrunden hält die sichere Seite.
            let anf_verzug = weg.div_ceil(n) - VERZUG;
            // Hüllstufe: Wert für das Sample κ liegt VERZUG später im Ring
            let huell_verzug = weg / n - VERZUG;
            let huell_bruch = (weg % n) as f64 / n as f64;
            *lage = Lage { stufen, n, abgriff, anf_verzug, huell_verzug, huell_bruch };
        }
        let oben_lang = KASKADE_FAKTOR * rahmen + 2;
        let basis_lang = rahmen + 4;
        let spitze_fenster = (SPITZE_HALTEN_S * sr).ceil() as usize;
        let halten = |max: usize| -> [GleitMaximum; 2] { [GleitMaximum::neu(max), GleitMaximum::neu(max)] };
        let ringe = |lang: usize| -> [Ring; 2] { [Ring::neu(lang), Ring::neu(lang)] };
        let mut l = Limiter {
            sr,
            latenz,
            la_max,
            lagen,
            gain: Rampe::neu(db_zu_faktor(d.verstaerkung_db), RAMPE_S, sr),
            deckel: Rampe::neu(db_zu_faktor(d.deckel_db), RAMPE_S, sr),
            einheit_mix: Rampe::neu(1.0, RAMPE_S, sr),
            differenz_mix: Rampe::neu(0.0, RAMPE_S, sr),
            dc_mix: Rampe::neu(0.0, RAMPE_S, sr),
            link_trans: Rampe::neu(d.kopplung_transienten, RAMPE_S, sr),
            link_rel: Rampe::neu(d.kopplung_release, RAMPE_S, sr),
            stil: d.stil,
            profil: StilProfil::von(d.stil),
            lookahead_ms: d.lookahead_ms,
            attack_ms: d.attack_ms,
            release_ms: d.release_ms,
            ueber: d.ueberabtastung,
            true_peak: d.true_peak,
            dither: d.dither,
            dither_form: d.dither_form,
            einheit_an: d.einheit_abhoeren,
            differenz_an: d.differenz_abhoeren,
            sidechain_an: d.sidechain_ausloeser,
            gain_db_soll: d.verstaerkung_db,
            deckel_db_soll: d.deckel_db,
            neu_rechnen: true,
            stufen_aktiv: 0,
            anhang2_tief: spitzen::anhang2_tief(),
            dc_g: g / (1.0 + g),
            dc: [DcHp::default(); 2],
            dc_sc: [DcHp::default(); 2],
            spitze: [Hauptspitze::neu(); 2],
            // Butterworth 4. Ordnung: zwei Abschnitte mit Q 0,5412 und 1,3066
            tief: [[Biquad::tiefpass(HUELLKURVE_BIS_HZ, 0.541_196_1, sr), Biquad::tiefpass(HUELLKURVE_BIS_HZ, 1.306_563, sr)]; 2],
            phasen: [Phasenteiler::neu(HUELLKURVE_AB_HZ, sr); 2],
            huell_ring: ringe(VERZUG + 1),
            spitze_halten: halten(spitze_fenster),
            anf_ring: ringe(basis_lang),
            huell_halten: halten(la_max + 1),
            huell: Huellstufe::neu(),
            huell_ring_g: ringe(basis_lang),
            nach: Nachbetonung::neu(sr),
            nach_faktor: [1.0; 2],
            hoch: [KaskadeHoch::neu(sr), KaskadeHoch::neu(sr)],
            runter: [KaskadeRunter::neu(sr), KaskadeRunter::neu(sr)],
            hoch_sc: [KaskadeHoch::neu(sr), KaskadeHoch::neu(sr)],
            oben: ringe(oben_lang),
            oben_sc: ringe(oben_lang),
            trans_halten: halten(KASKADE_FAKTOR * la_max + 1),
            trans_glatt: [Dreieck::neu(KASKADE_FAKTOR * la_max), Dreieck::neu(KASKADE_FAKTOR * la_max)],
            wache: [Wache::neu(sr), Wache::neu(sr)],
            ein_ring: ringe(latenz + 1),
            roh_ring: Ring::neu(latenz + 1),
            dither_z: [Dither::neu(0), Dither::neu(1)],
            lautheit: Lautheitsmesser::neu(sr),
            ruecksetz_gesehen: 0,
            wahre_spitze_hoechst: 0.0,
            spitze_hoechst: 0.0,
            minderung_hoechst: 0.0,
            eimer_laenge: (sr * Verlauf::PUNKT_S).round().max(1.0) as usize,
            eimer_zaehler: 0,
            eimer: [0.0; 3],
            eimer_roh: 0.0,
            alt_eimer_laenge: (sr / 60.0).round().max(1.0) as usize,
            alt_eimer_zaehler: 0,
            alt_eimer: [0.0; 3],
        };
        for k in 0..2 {
            l.spitze_halten[k].fenster(spitze_fenster);
            l.huell_ring_g[k].fuellen(1.0);
        }
        l.einstellen();
        l
    }

    /// Koeffizienten und Fenster aus den Einstellungen rechnen (kein Speicher).
    fn einstellen(&mut self) {
        self.neu_rechnen = false;
        self.profil = StilProfil::von(self.stil);
        self.huell.einstellen(&self.profil.huell, self.attack_ms, self.release_ms, self.sr);
        self.nach.einstellen(nachbetonung::staerke(self.profil.nachbetonung, self.attack_ms));
        if !self.nach.aktiv() {
            self.nach_faktor = [1.0; 2];
        }
        let stufen = self.ueber as usize;
        if stufen != self.stufen_aktiv {
            // andere Rate: Filter und alles bei der hohen Rate leeren
            self.stufen_aktiv = stufen;
            for k in 0..2 {
                self.hoch[k].zuruecksetzen();
                self.runter[k].zuruecksetzen();
                self.hoch_sc[k].zuruecksetzen();
                self.oben[k].fuellen(0.0);
                self.oben_sc[k].fuellen(0.0);
                self.trans_halten[k].zuruecksetzen();
                self.trans_glatt[k].fuellen(0.0);
            }
        }
        let n = 1usize << stufen;
        let la_regler = ((self.lookahead_ms.max(self.profil.halten_min_ms) * 0.001 * self.sr).round() as usize).min(self.la_max);
        let la_trans = ((self.profil.lookahead_ms(self.lookahead_ms) * 0.001 * self.sr * n as f64).round() as usize).min(n * self.la_max);
        // Haltezeit der Transientenstufe: mindestens ihre Vorausschau (sonst hielte der Deckel
        // nicht), je Stil auch länger
        let halten = la_trans.max(((self.profil.trans_halten_ms * 0.001 * self.sr * n as f64).round() as usize).min(n * self.la_max));
        for k in 0..2 {
            self.huell_halten[k].fenster(la_regler + 1);
            self.trans_halten[k].fenster(halten + 1);
            self.trans_glatt[k].spanne(la_trans);
        }
    }

    /// Vorausschau der Transientenstufe in Samples der hohen Rate, wie eingestellt
    #[inline]
    fn la_trans(&self) -> usize {
        self.trans_glatt[0].spanne_laenge()
    }

    /// Faktor hinter dem Deckel für 1:1 Abhören und Differenz abhören: nimmt Verstärkung
    /// **und** Deckel weg (der Ausgang steht dann beim Kehrwert der Verstärkung).
    #[inline]
    fn einheit_ziel(&self) -> f64 {
        if self.einheit_an || self.differenz_an { db_zu_faktor(-self.gain_db_soll - self.deckel_db_soll) } else { 1.0 }
    }

    /// Ziel der Begrenzung bezogen auf den Deckel (knapp unter 1): der größte Fehler des
    /// Dithers ist abgezogen, damit der gerundete Ausgang den Deckel hält.
    fn ziel(&self) -> f64 {
        match self.dither.bits() {
            None => ZIEL_RAND,
            Some(bits) => {
                let lsb = 1.0 / (1u64 << (bits - 1)) as f64;
                let deckel = db_zu_faktor(self.deckel_db_soll).max(1.0e-3);
                (ZIEL_RAND - DITHER_ZWISCHEN * dither::spitze_lsb(self.dither_form) * lsb / deckel).max(0.5)
            }
        }
    }

    fn messung_zuruecksetzen(&mut self) {
        self.lautheit.zuruecksetzen();
        self.wahre_spitze_hoechst = 0.0;
        self.spitze_hoechst = 0.0;
        self.minderung_hoechst = 0.0;
    }
}

#[inline]
fn db_f32(linear: f64) -> f32 {
    if linear > 1.0e-10 { db(linear) as f32 } else { -200.0 }
}

impl Geraet for Limiter {
    fn parameter(&mut self, id: u32, wert: f64) {
        use limiter_param::*;
        if !wert.is_finite() {
            return;
        }
        match id {
            VERSTAERKUNG => {
                self.gain_db_soll = wert.clamp(0.0, 30.0);
                self.gain.ziel(db_zu_faktor(self.gain_db_soll));
                self.einheit_mix.ziel(self.einheit_ziel());
            }
            DECKEL | DECKEL_VOLL => {
                self.deckel_db_soll = wert.clamp(-30.0, 0.0);
                self.deckel.ziel(db_zu_faktor(self.deckel_db_soll));
                self.einheit_mix.ziel(self.einheit_ziel());
            }
            // (die alten IDs liefern nur ihre alten Stufen und Bereiche, siehe `limiter_param`)
            STIL | STIL_VOLL => {
                let neu = LimiterStil::aus_index(wert.round().max(0.0) as usize);
                if neu != self.stil {
                    self.stil = neu;
                    self.neu_rechnen = true;
                }
            }
            LOOKAHEAD => {
                self.lookahead_ms = wert.clamp(0.0, LOOKAHEAD_MAX_MS);
                self.neu_rechnen = true;
            }
            ATTACK | ATTACK_VOLL => {
                self.attack_ms = wert.clamp(0.0, 10_000.0);
                self.neu_rechnen = true;
            }
            RELEASE | RELEASE_VOLL => {
                self.release_ms = wert.clamp(0.0, 10_000.0);
                self.neu_rechnen = true;
            }
            KOPPLUNG_TRANSIENTEN => self.link_trans.ziel(wert.clamp(0.0, 1.0)),
            KOPPLUNG_RELEASE => self.link_rel.ziel(wert.clamp(0.0, 1.0)),
            UEBERABTASTUNG | UEBERABTASTUNG_VOLL => {
                let neu = LimiterUeberabtastung::aus_index(wert.round().max(0.0) as usize);
                if neu != self.ueber {
                    self.ueber = neu;
                    self.neu_rechnen = true;
                }
            }
            TRUE_PEAK => self.true_peak = wert >= 0.5,
            DC_FILTER => self.dc_mix.ziel(if wert >= 0.5 { 1.0 } else { 0.0 }),
            DITHER | DITHER_VOLL => self.dither = LimiterDither::aus_index(wert.round().max(0.0) as usize),
            EINHEIT => {
                self.einheit_an = wert >= 0.5;
                self.einheit_mix.ziel(self.einheit_ziel());
            }
            DIFFERENZ => {
                self.differenz_an = wert >= 0.5;
                self.differenz_mix.ziel(if self.differenz_an { 1.0 } else { 0.0 });
                self.einheit_mix.ziel(self.einheit_ziel());
            }
            DITHER_FORM => self.dither_form = LimiterDitherForm::aus_index(wert.round().max(0.0) as usize),
            SIDECHAIN => self.sidechain_an = wert >= 0.5,
            _ => {}
        }
    }

    fn einrasten(&mut self) {
        self.gain.einrasten();
        self.deckel.einrasten();
        self.einheit_mix.einrasten();
        self.differenz_mix.einrasten();
        self.dc_mix.einrasten();
        self.link_trans.einrasten();
        self.link_rel.einrasten();
        self.einstellen();
    }

    fn latenz(&self) -> usize {
        self.latenz
    }

    fn prozess(&mut self, l: &mut [f32], r: &mut [f32], sidechain: Option<[&[f32]; 2]>, anzeige: &Anzeige) {
        let _schutz = Schutz::an();
        let n_block = l.len().min(r.len());
        let az = &anzeige.limiter;
        if self.neu_rechnen {
            self.einstellen();
        }
        let stand = az.ruecksetz_stand();
        if stand != self.ruecksetz_gesehen {
            self.ruecksetz_gesehen = stand;
            self.messung_zuruecksetzen();
        }
        let pause = az.lautheit_pause.load(Ordering::Relaxed);
        let sc = if self.sidechain_an { sidechain.filter(|[a, b]| a.len() >= n_block && b.len() >= n_block) } else { None };
        let lage = self.lagen[self.stufen_aktiv];
        let (stufen, n) = (lage.stufen, lage.n);
        let la_trans = self.la_trans();
        let tp = self.true_peak;
        let huellkurve = self.profil.huellkurve;
        let ziel = self.ziel();
        // (bezogen auf das Ziel und, bei True Peak, auf das, was Anhang 2 bei tiefen Tönen mehr liest)
        let ziel_kehrwert = if tp { self.anhang2_tief / ziel } else { 1.0 / ziel };
        let wachart = if tp { Wachart::WahreSpitze } else { Wachart::Sample };
        let dither_skala = self.dither.bits().map(|b| (1u64 << (b - 1)) as f64);
        // Abgriffe
        let det_verzug = lage.abgriff - la_trans;
        // Vorausschau in ganzen Samples der Basisrate, abgerundet: die Anforderung der Basisrate
        // wird nie zu spät gelesen
        let anf_verzug = lage.anf_verzug - la_trans / n;
        // Mit Überabtastung sieht die Transientenstufe die Samples der hohen Rate selbst. Die
        // Spitze der Basisrate zählt dann zusätzlich nur bei True Peak und wenn die Vorausschau
        // mindestens zwei Samples der Basisrate glättet (sonst wäre sie eine Treppe im Signal).
        let ohne_basis = stufen > 0 && (!tp || la_trans < 2 * n);
        let kopplung_nur_rest = self.profil.kopplung_nur_rest();
        let nach_an = self.nach.aktiv();

        let mut block_minderung = 0.0f64;
        let mut letzte_minderung = [0.0f64; 2];
        let mut block_tp = [0.0f64; 2];
        let mut block_sp = [0.0f64; 2];
        let mut block_ein = [0.0f64; 2];

        for i in 0..n_block {
            // 1. Selbstheilung, DC-Filter, Verstärkung
            let mut x = [if l[i].is_finite() { l[i] as f64 } else { 0.0 }, if r[i].is_finite() { r[i] as f64 } else { 0.0 }];
            let dc = self.dc_mix.weiter();
            let g_ein = self.gain.weiter();
            let mut roh = 0.0f64;
            for k in 0..2 {
                let hp = self.dc[k].schritt(x[k], self.dc_g);
                let ohne_dc = x[k] + (hp - x[k]) * dc;
                roh = roh.max(ohne_dc.abs());
                // (Nachbetonung: gehört zum Signal vor dem Limiter, er begrenzt auch sie)
                x[k] = ohne_dc * g_ein * self.nach_faktor[k];
            }
            // Schlüssel: das Signal selbst oder die Sidechain (gleich behandelt)
            let mut key = x;
            if let Some([a, b]) = sc {
                let roh = [if a[i].is_finite() { a[i] as f64 } else { 0.0 }, if b[i].is_finite() { b[i] as f64 } else { 0.0 }];
                for k in 0..2 {
                    let hp = self.dc_sc[k].schritt(roh[k], self.dc_g);
                    key[k] = (roh[k] + (hp - roh[k]) * dc) * g_ein;
                }
            }

            // 2. Spitze des Schlüssels bei der Basisrate (gilt für das Stück ab dem Sample, das
            //    VERZUG zurückliegt), Anforderung für beide Stufen
            let link_r = self.link_rel.weiter();
            let link_t = self.link_trans.weiter();
            let mut v_db = [0.0f64; 2];
            for k in 0..2 {
                let mut p = if tp { self.spitze[k].schritt(key[k]) } else { self.spitze[k].schritt_nur_sample(key[k]) };
                // Klirrarme Stile: Die Hüllkurve des Tieftonanteils (unter 700 Hz), zeitgleich
                // zur Spitze und begrenzt auf die Spitze der letzten 30 ms, füllt die Lücken
                // zwischen den Halbwellen eines tiefen Tons. Für ihn ist die Anforderung damit
                // vom ersten Zyklus an konstant. Töne darüber hält die Transientenstufe selbst
                // (`trans_halten_ms`); dichte Musik gibt sie zwischen den Spitzen wieder frei.
                if huellkurve {
                    let tief = self.tief[k][0].schritt(key[k]);
                    let tief = self.tief[k][1].schritt(tief);
                    let e_alt = self.huell_ring[k].alt(VERZUG - 1);
                    self.huell_ring[k].schreiben(self.phasen[k].huellkurve(tief));
                    let gehalten = self.spitze_halten[k].schritt(p);
                    p = p.max((e_alt * HUELLKURVE_RAND).min(gehalten));
                }
                let p = p * ziel_kehrwert;
                // Für die Transientenstufe: ohne Überabtastung ist das ihr Detektor; mit
                // Überabtastung liest er einen Ton unabhängig von der Lage der Samples gleich,
                // was die Samples der hohen Rate bei 2× und 4× nicht tun. Beim harten Abschneiden
                // mit Überabtastung kommt von hier nichts: Eine Treppe im Takt der Basisrate
                // würde zurückfalten, was die Überabtastung gewinnt.
                self.anf_ring[k].schreiben(if p > 1.0 && !ohne_basis { 1.0 - 1.0 / p } else { 0.0 });
                let u = if p > 1.0 { db(p) } else { 0.0 };
                v_db[k] = self.huell_halten[k].schritt(u);
            }
            // 3. Hüllstufe (Kanäle über die Anforderung gekoppelt)
            let v_max = v_db[0].max(v_db[1]);
            for k in 0..2 {
                let v = v_db[k] + (v_max - v_db[k]) * link_r;
                let s = self.huell.schritt(k, v);
                self.huell_ring_g[k].schreiben(if s > 0.0 { (-s * (std::f64::consts::LN_10 / 20.0)).exp() } else { 1.0 });
                if nach_an {
                    // was die Transientenstufe allein trägt: Anforderung minus Hüllstufe
                    let b = self.nach.schritt(k, v - s);
                    self.nach_faktor[k] = if b > 0.0 { (b * (std::f64::consts::LN_10 / 20.0)).exp() } else { 1.0 };
                }
            }

            // 4. hoch tasten
            let mut oben = [[0.0f64; KASKADE_FAKTOR]; 2];
            let mut oben_sc = [[0.0f64; KASKADE_FAKTOR]; 2];
            for k in 0..2 {
                if stufen > 0 {
                    self.hoch[k].schritt(x[k], stufen, &mut oben[k]);
                    if sc.is_some() {
                        self.hoch_sc[k].schritt(key[k], stufen, &mut oben_sc[k]);
                    }
                } else {
                    oben[k][0] = x[k];
                    oben_sc[k][0] = key[k];
                }
            }
            // Anforderung der Basisrate am Detektor und Hüllstufe an der Verstärkung
            let mut anf_basis = [0.0f64; 2];
            let mut huell = [[1.0f64; 3]; 2];
            for k in 0..2 {
                anf_basis[k] = self.anf_ring[k].alt(anf_verzug);
                if n > 1 {
                    // Die Samples der hohen Rate eines Schritts fallen in bis zu drei Stücke der
                    // Basisrate (Bruchteile der Laufzeit): alle drei zählen
                    anf_basis[k] = anf_basis[k].max(self.anf_ring[k].alt(anf_verzug - 1)).max(self.anf_ring[k].alt(anf_verzug - 2));
                }
                // Werte für die Samples κ − 1, κ, κ + 1 um die Verstärkung herum
                huell[k] = [self.huell_ring_g[k].alt(lage.huell_verzug + 1), self.huell_ring_g[k].alt(lage.huell_verzug), self.huell_ring_g[k].alt(lage.huell_verzug - 1)];
            }
            // 5. hohe Rate: Transientenstufe, Minimum mit der Hüllstufe, Verstärkung
            let inv_n = 1.0 / n as f64;
            let mut g_min = [1.0f64; 2];
            for j in 0..n {
                let mut m = [0.0f64; 2];
                for k in 0..2 {
                    self.oben[k].schreiben(oben[k][j]);
                    let schluessel = if sc.is_some() {
                        self.oben_sc[k].schreiben(oben_sc[k][j]);
                        self.oben_sc[k].alt(det_verzug)
                    } else {
                        self.oben[k].alt(det_verzug)
                    };
                    let p = schluessel.abs() * ziel_kehrwert;
                    m[k] = if p > 1.0 { 1.0 - 1.0 / p } else { 0.0 }.max(anf_basis[k]);
                }
                // Hüllstufe an dieser Stelle zwischen zwei Samples der Basisrate
                let lage_bruch = j as f64 * inv_n - lage.huell_bruch;
                let mut g_huell = [1.0f64; 2];
                for k in 0..2 {
                    let h = &huell[k];
                    g_huell[k] = if lage_bruch >= 0.0 { h[1] + (h[2] - h[1]) * lage_bruch } else { h[1] + (h[0] - h[1]) * (-lage_bruch) };
                }
                // Kopplung der Transientenstufe. Klassische Stile: die ganze Anforderung des
                // anderen Kanals. Klirrarme Stile: nur der Teil, den dessen Hüllstufe noch nicht
                // trägt (siehe `StilProfil::kopplung_nur_rest`)
                let rest = if kopplung_nur_rest && link_t > 0.0 {
                    [
                        if m[0] > 0.0 || g_huell[0] < 1.0 { (1.0 - (1.0 - m[0]) / g_huell[0]).max(0.0) } else { 0.0 },
                        if m[1] > 0.0 || g_huell[1] < 1.0 { (1.0 - (1.0 - m[1]) / g_huell[1]).max(0.0) } else { 0.0 },
                    ]
                } else {
                    [0.0, 0.0]
                };
                for k in 0..2 {
                    // … zusätzlich zu dem, was die eigene Hüllstufe schon wegnimmt (die beiden
                    // Stufen wirken über das Minimum; für den gekoppelten Kanal muss der Rest
                    // deshalb auf seine Hüllstufe aufsetzen)
                    let gekoppelt = if !kopplung_nur_rest {
                        m[1 - k]
                    } else if rest[1 - k] > 0.0 {
                        1.0 - g_huell[k] * (1.0 - rest[1 - k])
                    } else {
                        0.0
                    };
                    let mk = m[k] + (m[k].max(gekoppelt) - m[k]) * link_t;
                    let g_t = 1.0 - self.trans_glatt[k].schritt(self.trans_halten[k].schritt(mk));
                    let g_h = g_huell[k];
                    let g = g_t.min(g_h);
                    g_min[k] = g_min[k].min(g);
                    oben[k][j] = self.oben[k].alt(lage.abgriff) * g;
                }
            }
            // 6. herunter tasten, Wachstufe, Deckel, Dither
            let deckel = self.deckel.weiter();
            let einheit = self.einheit_mix.weiter();
            let differenz = self.differenz_mix.weiter();
            let mut y = [0.0f64; 2];
            let mut tp_aus = [0.0f64; 2];
            for k in 0..2 {
                let unten = if stufen > 0 { self.runter[k].schritt(&oben[k], stufen) } else { oben[k][0] };
                let (w, p) = self.wache[k].schritt(unten, wachart, ziel);
                let mut v = w.clamp(-ziel, ziel) * deckel;
                if let Some(skala) = dither_skala {
                    v = self.dither_z[k].schritt(v, skala, self.dither_form);
                }
                y[k] = if v.is_finite() { v } else { 0.0 };
                tp_aus[k] = p.min(ziel) * deckel;
            }
            // Eingang nach der Verstärkung, zeitgleich zum Ausgang
            let mut ein = [0.0f64; 2];
            for k in 0..2 {
                ein[k] = self.ein_ring[k].alt(self.latenz - 1);
                self.ein_ring[k].schreiben(x[k]);
            }
            let ein_roh = self.roh_ring.alt(self.latenz - 1) as f32;
            self.roh_ring.schreiben(roh);
            // 7. Ausgang: Deckel wie eingestellt, 1:1 Abhören, Differenz abhören
            let aus = [
                (y[0] + (ein[0] * deckel - 2.0 * y[0]) * differenz) * einheit,
                (y[1] + (ein[1] * deckel - 2.0 * y[1]) * differenz) * einheit,
            ];
            l[i] = aus[0] as f32;
            r[i] = aus[1] as f32;

            // 8. Messung am Ausgang vor 1:1 und Differenz (linear akkumulieren, `log10` nur bei Bedarf)
            if !pause {
                self.lautheit.schritt(y[0], y[1]);
            }
            for k in 0..2 {
                block_tp[k] = block_tp[k].max(tp_aus[k]);
                block_sp[k] = block_sp[k].max(y[k].abs());
                block_ein[k] = block_ein[k].max(ein[k].abs());
            }
            let g_beide = g_min[0].min(g_min[1]);
            let m_beide = if g_beide < 1.0 { -db(g_beide) } else { 0.0 };
            letzte_minderung = if g_min[0] < 1.0 || g_min[1] < 1.0 {
                [if g_min[0] < 1.0 { -db(g_min[0]) } else { 0.0 }, if g_min[1] < 1.0 { -db(g_min[1]) } else { 0.0 }]
            } else {
                [0.0, 0.0]
            };
            block_minderung = block_minderung.max(m_beide);
            let ein_beide = ein[0].abs().max(ein[1].abs()) as f32;
            let aus_beide = if tp { tp_aus[0].max(tp_aus[1]) } else { y[0].abs().max(y[1].abs()) } as f32;
            self.eimer[0] = self.eimer[0].max(ein_beide);
            self.eimer[1] = self.eimer[1].max(aus_beide);
            self.eimer[2] = self.eimer[2].max(m_beide as f32);
            self.eimer_roh = self.eimer_roh.max(ein_roh);
            self.eimer_zaehler += 1;
            if self.eimer_zaehler >= self.eimer_laenge {
                let w = self.lautheit.werte();
                az.verlauf.schieben(VerlaufPunkt { ein: self.eimer[0], aus: self.eimer[1], minderung_db: self.eimer[2], lufs: w.momentan, lufs_kurzzeit: w.kurzzeit, lufs_integriert: w.integriert, ein_roh: self.eimer_roh });
                self.eimer_zaehler = 0;
                self.eimer = [0.0; 3];
                self.eimer_roh = 0.0;
            }
            self.alt_eimer[0] = self.alt_eimer[0].max(ein_beide);
            self.alt_eimer[1] = self.alt_eimer[1].max(aus_beide);
            self.alt_eimer[2] = self.alt_eimer[2].max(m_beide as f32);
            self.alt_eimer_zaehler += 1;
            if self.alt_eimer_zaehler >= self.alt_eimer_laenge {
                anzeige.limiter_verlauf.schieben(self.alt_eimer[0], self.alt_eimer[1], self.alt_eimer[2]);
                self.alt_eimer_zaehler = 0;
                self.alt_eimer = [0.0; 3];
            }
        }

        // Anzeige je Block
        self.minderung_hoechst = self.minderung_hoechst.max(block_minderung);
        for k in 0..2 {
            self.wahre_spitze_hoechst = self.wahre_spitze_hoechst.max(block_tp[k]);
            self.spitze_hoechst = self.spitze_hoechst.max(block_sp[k]);
            az.ein_spitze_db[k].anheben(db_f32(block_ein[k]));
            az.aus_spitze_db[k].anheben(db_f32(block_sp[k]));
            az.aus_wahre_spitze_db[k].anheben(db_f32(block_tp[k]));
            az.minderung_db[k].setzen(letzte_minderung[k] as f32);
        }
        az.minderung_max_db.anheben(block_minderung as f32);
        az.minderung_hoechst_db.setzen(self.minderung_hoechst as f32);
        az.wahre_spitze_hoechst_db.setzen(db_f32(self.wahre_spitze_hoechst));
        az.spitze_hoechst_db.setzen(db_f32(self.spitze_hoechst));
        let w = self.lautheit.werte();
        az.lufs_momentan.setzen(w.momentan);
        az.lufs_kurzzeit.setzen(w.kurzzeit);
        az.lufs_integriert.setzen(w.integriert);
        az.lautheitsbereich_lu.setzen(w.bereich_lu);
        az.lautheitsbereich_von_lufs.setzen(w.bereich_von);
        az.lautheitsbereich_bis_lufs.setzen(w.bereich_bis);
        az.lufs_momentan_hoechst.setzen(w.momentan_max);
        az.lufs_kurzzeit_hoechst.setzen(w.kurzzeit_max);
        az.kanal_momentan[0].setzen(w.kanal_momentan[0]);
        az.kanal_momentan[1].setzen(w.kanal_momentan[1]);
        az.mess_sekunden.setzen(w.sekunden);
        az.latenz_samples.store(self.latenz as u32, Ordering::Relaxed);
        az.faktor.store(n as u32, Ordering::Relaxed);
        az.sidechain_aktiv.store(sc.is_some(), Ordering::Relaxed);
        // gemeinsame und frühere Felder
        anzeige.minderung_db.setzen(letzte_minderung[0].max(letzte_minderung[1]) as f32);
        anzeige.minderung_max_db.anheben(block_minderung as f32);
        if block_minderung > 0.05 {
            anzeige.limiter_aktiv.store(true, Ordering::Relaxed);
        }
        anzeige.limiter_tp_db.anheben(db_f32(block_tp[0].max(block_tp[1])));
        anzeige.limiter_lufs_kurz.setzen(w.kurzzeit);
    }

    fn zuruecksetzen(&mut self) {
        self.dc = [DcHp::default(); 2];
        self.dc_sc = [DcHp::default(); 2];
        for k in 0..2 {
            self.spitze[k].zuruecksetzen();
            self.tief[k][0].z = [0.0; 2];
            self.tief[k][1].z = [0.0; 2];
            self.phasen[k].zuruecksetzen();
            self.huell_ring[k].fuellen(0.0);
            self.spitze_halten[k].zuruecksetzen();
            self.anf_ring[k].fuellen(0.0);
            self.huell_halten[k].zuruecksetzen();
            self.huell_ring_g[k].fuellen(1.0);
            self.nach_faktor[k] = 1.0;
            self.hoch[k].zuruecksetzen();
            self.runter[k].zuruecksetzen();
            self.hoch_sc[k].zuruecksetzen();
            self.oben[k].fuellen(0.0);
            self.oben_sc[k].fuellen(0.0);
            self.trans_halten[k].zuruecksetzen();
            self.trans_glatt[k].fuellen(0.0);
            self.wache[k].zuruecksetzen();
            self.ein_ring[k].fuellen(0.0);
            self.dither_z[k].zuruecksetzen();
        }
        self.roh_ring.fuellen(0.0);
        self.eimer_roh = 0.0;
        self.huell.zuruecksetzen();
        self.nach.zuruecksetzen();
        self.lautheit.alles_zuruecksetzen();
        self.wahre_spitze_hoechst = 0.0;
        self.spitze_hoechst = 0.0;
        self.minderung_hoechst = 0.0;
        self.eimer_zaehler = 0;
        self.eimer = [0.0; 3];
        self.alt_eimer_zaehler = 0;
        self.alt_eimer = [0.0; 3];
    }
}
