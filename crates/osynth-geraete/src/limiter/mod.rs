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
use crate::bausteine::fenster::DreieckStereo;
use crate::bausteine::glaettung::{Rampe, db_zu_faktor};
use crate::bausteine::huellkurve::{GleitMaximum, db};
use crate::bausteine::phasenteiler::Phasenteiler;
use crate::bausteine::ueberabtastung::{KASKADE_FAKTOR, KASKADE_STUFEN, KaskadeHochStereo, KaskadeRunterStereo, kaskade_latenz, kaskade_laufzeit_hoch, kaskade_laufzeit_oben};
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

/// Stereo-Ring (Zweierpotenz-Bitmaske, 0 Verzweigungen) für gepaarte Verzögerung.
struct RingStereo {
    d: Box<[[f64; 2]]>,
    maske: usize,
    pos: usize,
}

impl RingStereo {
    fn neu(lang: usize) -> RingStereo {
        let cap = lang.max(1).next_power_of_two();
        RingStereo { d: vec![[0.0; 2]; cap].into_boxed_slice(), maske: cap - 1, pos: 0 }
    }

    #[inline(always)]
    fn schreiben(&mut self, x: [f64; 2]) {
        self.pos = (self.pos + 1) & self.maske;
        self.d[self.pos] = x;
    }

    #[inline(always)]
    fn alt(&self, verzug: usize) -> [f64; 2] {
        self.d[self.pos.wrapping_sub(verzug) & self.maske]
    }

    fn fuellen(&mut self, v: [f64; 2]) {
        self.d.fill(v);
    }
}

/// Einfacher Ring (Zweierpotenz-Bitmaske) für eine Verzögerung.
struct Ring {
    d: Box<[f64]>,
    maske: usize,
    pos: usize,
}

impl Ring {
    fn neu(lang: usize) -> Ring {
        let cap = lang.max(1).next_power_of_two();
        Ring { d: vec![0.0; cap].into_boxed_slice(), maske: cap - 1, pos: 0 }
    }

    /// `x` schreiben (wird der jüngste Wert, Verzögerung 0).
    #[inline(always)]
    fn schreiben(&mut self, x: f64) {
        self.pos = (self.pos + 1) & self.maske;
        self.d[self.pos] = x;
    }

    /// Wert, der `verzug` Schritte zurückliegt (0 = der jüngste). `verzug < Länge`.
    #[inline(always)]
    fn alt(&self, verzug: usize) -> f64 {
        self.d[self.pos.wrapping_sub(verzug) & self.maske]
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
    // Überabtastung (Stereo-gepaart, SIMD-FIR)
    hoch: KaskadeHochStereo,
    runter: KaskadeRunterStereo,
    hoch_sc: KaskadeHochStereo,
    // hohe Rate: Signal und Schlüssel
    oben: RingStereo,
    oben_sc: RingStereo,
    trans_halten: [GleitMaximum; 2],
    trans_glatt: DreieckStereo,
    /// Countdown: 0 = `trans_halten` & `trans_glatt` sind auf beiden Kanälen leer -> überspringen
    trans_aktiv_rest: usize,
    trans_aktiv_voll: usize,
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
    // Verlauf: neuer Ring (400 Punkte je Sekunde) und alter (60 je Sekunde); linearer g_min spart log10/Sample
    eimer_laenge: usize,
    eimer_zaehler: usize,
    eimer: [f32; 2],
    eimer_g_min: f64,
    eimer_roh: f32,
    alt_eimer_laenge: usize,
    alt_eimer_zaehler: usize,
    alt_eimer: [f32; 2],
    alt_eimer_g_min: f64,
    // Stille-Schnellpfad (blockgrößen-invariant)
    hat_signal: bool,
    stille_proben: usize,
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
            hoch: KaskadeHochStereo::neu(sr),
            runter: KaskadeRunterStereo::neu(sr),
            hoch_sc: KaskadeHochStereo::neu(sr),
            oben: RingStereo::neu(oben_lang),
            oben_sc: RingStereo::neu(oben_lang),
            trans_halten: halten(KASKADE_FAKTOR * la_max + 1),
            trans_glatt: DreieckStereo::neu(KASKADE_FAKTOR * la_max),
            trans_aktiv_rest: 0,
            trans_aktiv_voll: 8,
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
            eimer: [0.0; 2],
            eimer_g_min: 1.0,
            eimer_roh: 0.0,
            alt_eimer_laenge: (sr / 60.0).round().max(1.0) as usize,
            alt_eimer_zaehler: 0,
            alt_eimer: [0.0; 2],
            alt_eimer_g_min: 1.0,
            hat_signal: false,
            stille_proben: 0,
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
            self.hoch.zuruecksetzen();
            self.runter.zuruecksetzen();
            self.hoch_sc.zuruecksetzen();
            self.oben.fuellen([0.0; 2]);
            self.oben_sc.fuellen([0.0; 2]);
            for k in 0..2 {
                self.trans_halten[k].zuruecksetzen();
            }
            self.trans_glatt.fuellen([0.0; 2]);
            self.trans_aktiv_rest = 0;
        }
        let n = 1usize << stufen;
        let la_regler = ((self.lookahead_ms.max(self.profil.halten_min_ms) * 0.001 * self.sr).round() as usize).min(self.la_max);
        let la_trans = ((self.profil.lookahead_ms(self.lookahead_ms) * 0.001 * self.sr * n as f64).round() as usize).min(n * self.la_max);
        // Haltezeit der Transientenstufe: mindestens ihre Vorausschau (sonst hielte der Deckel
        // nicht), je Stil auch länger
        let halten = la_trans.max(((self.profil.trans_halten_ms * 0.001 * self.sr * n as f64).round() as usize).min(n * self.la_max));
        self.trans_aktiv_voll = halten + 1 + la_trans + 8;
        for k in 0..2 {
            self.huell_halten[k].fenster(la_regler + 1);
            self.trans_halten[k].fenster(halten + 1);
        }
        self.trans_glatt.spanne(la_trans);
        if self.trans_aktiv_rest > 0 {
            self.trans_aktiv_rest = self.trans_aktiv_voll;
        }
    }

    /// Vorausschau der Transientenstufe in Samples der hohen Rate, wie eingestellt
    #[inline]
    fn la_trans(&self) -> usize {
        self.trans_glatt.spanne_laenge()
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

    #[inline]
    fn rampen_ruhen(&self) -> bool {
        !self.gain.laeuft()
            && !self.deckel.laeuft()
            && !self.einheit_mix.laeuft()
            && !self.differenz_mix.laeuft()
            && !self.dc_mix.laeuft()
            && !self.link_trans.laeuft()
            && !self.link_rel.laeuft()
    }

    fn zustand_still(&self) -> bool {
        if self.trans_aktiv_rest != 0 {
            return false;
        }
        if !self.huell.ruht() || !self.nach.ruht() || !self.lautheit.filter_still() {
            return false;
        }
        for k in 0..2 {
            if self.dc[k].s.abs() >= 1.0e-18 || self.dc_sc[k].s.abs() >= 1.0e-18 {
                return false;
            }
            if !self.wache[k].still() {
                return false;
            }
            if self.profil.huellkurve {
                if self.tief[k][0].z[0].abs() >= 1.0e-18
                    || self.tief[k][0].z[1].abs() >= 1.0e-18
                    || self.tief[k][1].z[0].abs() >= 1.0e-18
                    || self.tief[k][1].z[1].abs() >= 1.0e-18
                    || !self.phasen[k].still()
                {
                    return false;
                }
            }
        }
        true
    }

    /// Filter- und Ringzustände sauber auf 0 setzen, ohne Lautheits-Histogramme/Verlauf zu löschen.
    fn filter_leise_leeren(&mut self) {
        self.dc = [DcHp::default(); 2];
        self.dc_sc = [DcHp::default(); 2];
        self.hoch.zuruecksetzen();
        self.runter.zuruecksetzen();
        self.hoch_sc.zuruecksetzen();
        self.oben.fuellen([0.0; 2]);
        self.oben_sc.fuellen([0.0; 2]);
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
            self.trans_halten[k].zuruecksetzen();
            self.wache[k].zuruecksetzen();
            self.ein_ring[k].fuellen(0.0);
        }
        self.trans_glatt.fuellen([0.0; 2]);
        self.trans_aktiv_rest = 0;
        self.roh_ring.fuellen(0.0);
        self.huell.zuruecksetzen();
        self.nach.zuruecksetzen();
        self.lautheit.filter_leeren();
    }

    /// O(1)-Fortschritt von Lautheitsmesser und Verlaufs-Eimern über `m` stille Samples.
    #[inline]
    fn stille_vorruecken(&mut self, m: usize, pause: bool, anzeige: &Anzeige) {
        if m == 0 {
            return;
        }
        let az = &anzeige.limiter;
        let mut rest = m;
        while self.eimer_zaehler + rest >= self.eimer_laenge {
            let schritt = self.eimer_laenge - self.eimer_zaehler;
            rest -= schritt;
            if !pause {
                self.lautheit.vorruecken_stille(schritt);
            }
            let w = self.lautheit.werte();
            let m_db = if self.eimer_g_min < 1.0 { -db(self.eimer_g_min) as f32 } else { 0.0 };
            az.verlauf.schieben(VerlaufPunkt {
                ein: self.eimer[0],
                aus: self.eimer[1],
                minderung_db: m_db,
                lufs: w.momentan,
                lufs_kurzzeit: w.kurzzeit,
                lufs_integriert: w.integriert,
                ein_roh: self.eimer_roh,
            });
            self.eimer_zaehler = 0;
            self.eimer = [0.0; 2];
            self.eimer_g_min = 1.0;
            self.eimer_roh = 0.0;
        }
        self.eimer_zaehler += rest;
        if !pause {
            self.lautheit.vorruecken_stille(rest);
        }

        let mut alt_rest = m;
        while self.alt_eimer_zaehler + alt_rest >= self.alt_eimer_laenge {
            alt_rest -= self.alt_eimer_laenge - self.alt_eimer_zaehler;
            let m_db = if self.alt_eimer_g_min < 1.0 { -db(self.alt_eimer_g_min) as f32 } else { 0.0 };
            anzeige.limiter_verlauf.schieben(self.alt_eimer[0], self.alt_eimer[1], m_db);
            self.alt_eimer_zaehler = 0;
            self.alt_eimer = [0.0; 2];
            self.alt_eimer_g_min = 1.0;
        }
        self.alt_eimer_zaehler += alt_rest;
    }

    fn anzeige_schreiben(
        &mut self,
        anzeige: &Anzeige,
        n_os: usize,
        sc_aktiv: bool,
        block_g_min: f64,
        letzte_g: [f64; 2],
        block_tp: [f64; 2],
        block_sp: [f64; 2],
        block_ein: [f64; 2],
    ) {
        let az = &anzeige.limiter;
        let block_minderung = if block_g_min < 1.0 { -db(block_g_min) } else { 0.0 };
        let letzte_minderung = [
            if letzte_g[0] < 1.0 { -db(letzte_g[0]) } else { 0.0 },
            if letzte_g[1] < 1.0 { -db(letzte_g[1]) } else { 0.0 },
        ];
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
        az.faktor.store(n_os as u32, Ordering::Relaxed);
        az.sidechain_aktiv.store(sc_aktiv, Ordering::Relaxed);
        // gemeinsame und frühere Felder
        anzeige.minderung_db.setzen(letzte_minderung[0].max(letzte_minderung[1]) as f32);
        anzeige.minderung_max_db.anheben(block_minderung as f32);
        if block_minderung > 0.05 {
            anzeige.limiter_aktiv.store(true, Ordering::Relaxed);
        }
        anzeige.limiter_tp_db.anheben(db_f32(block_tp[0].max(block_tp[1])));
        anzeige.limiter_lufs_kurz.setzen(w.kurzzeit);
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
        if n_block == 0 {
            return;
        }
        let pause = az.lautheit_pause.load(Ordering::Relaxed);
        let sc = if self.sidechain_an { sidechain.filter(|[a, b]| a.len() >= n_block && b.len() >= n_block) } else { None };
        let lage = self.lagen[self.stufen_aktiv];
        let (stufen, n) = (lage.stufen, lage.n);
        let dither_skala = self.dither.bits().map(|b| (1u64 << (b - 1)) as f64);

        // O(1)-Stille-Schnellpfad (blockgrößen-invariant, ohne Dither)
        let mut start = 0usize;
        if !self.hat_signal && dither_skala.is_none() && self.rampen_ruhen() {
            let mut still_bis = n_block;
            for i in 0..n_block {
                let sc_still = match sc {
                    Some([a, b]) => a[i] == 0.0 && b[i] == 0.0,
                    None => true,
                };
                if l[i] != 0.0 || r[i] != 0.0 || !sc_still {
                    still_bis = i;
                    break;
                }
            }
            if still_bis > 0 {
                self.stille_vorruecken(still_bis, pause, anzeige);
                l[..still_bis].fill(0.0);
                r[..still_bis].fill(0.0);
                if still_bis == n_block {
                    self.anzeige_schreiben(anzeige, n, sc.is_some(), 1.0, [1.0; 2], [0.0; 2], [0.0; 2], [0.0; 2]);
                    return;
                }
                start = still_bis;
            }
            self.hat_signal = true;
            self.stille_proben = 0;
        }

        let la_trans = self.la_trans();
        let tp = self.true_peak;
        let huellkurve = self.profil.huellkurve;
        let ziel = self.ziel();
        let ziel_kehrwert = if tp { self.anhang2_tief / ziel } else { 1.0 / ziel };
        let wachart = if tp { Wachart::WahreSpitze } else { Wachart::Sample };
        let det_verzug = lage.abgriff - la_trans;
        let anf_verzug = lage.anf_verzug - la_trans / n;
        let ohne_basis = stufen > 0 && (!tp || la_trans < 2 * n);
        let kopplung_nur_rest = self.profil.kopplung_nur_rest();
        let nach_an = self.nach.aktiv();
        let trans_aktiv_voll = self.trans_aktiv_voll;
        let stille_schwelle = self.latenz + 128;

        let mut block_g_min = 1.0f64;
        let mut letzte_g = [1.0f64; 2];
        let mut block_tp = [0.0f64; 2];
        let mut block_sp = [0.0f64; 2];
        let mut block_ein = [0.0f64; 2];

        let mut i = start;
        while i < n_block {
            // 1. Selbstheilung, DC-Filter, Verstärkung
            let l_raw = l[i];
            let r_raw = r[i];
            let mut x = [if l_raw.is_finite() { l_raw as f64 } else { 0.0 }, if r_raw.is_finite() { r_raw as f64 } else { 0.0 }];
            let dc = self.dc_mix.weiter();
            let g_ein = self.gain.weiter();
            let mut roh = 0.0f64;
            for k in 0..2 {
                let hp = self.dc[k].schritt(x[k], self.dc_g);
                let ohne_dc = x[k] + (hp - x[k]) * dc;
                roh = roh.max(ohne_dc.abs());
                x[k] = ohne_dc * g_ein * self.nach_faktor[k];
            }
            let mut key = x;
            let mut sc_zero = true;
            if let Some([a, b]) = sc {
                let al = a[i];
                let br = b[i];
                sc_zero = al == 0.0 && br == 0.0;
                let roh_sc = [if al.is_finite() { al as f64 } else { 0.0 }, if br.is_finite() { br as f64 } else { 0.0 }];
                for k in 0..2 {
                    let hp = self.dc_sc[k].schritt(roh_sc[k], self.dc_g);
                    key[k] = (roh_sc[k] + (hp - roh_sc[k]) * dc) * g_ein;
                }
            }

            // 2. Spitze des Schlüssels bei der Basisrate
            let link_r = self.link_rel.weiter();
            let link_t = self.link_trans.weiter();
            let mut v_db = [0.0f64; 2];
            for k in 0..2 {
                let mut p = if tp { self.spitze[k].schritt(key[k]) } else { self.spitze[k].schritt_nur_sample(key[k]) };
                if huellkurve {
                    let tief = self.tief[k][0].schritt(key[k]);
                    let tief = self.tief[k][1].schritt(tief);
                    let e_alt = self.huell_ring[k].alt(VERZUG - 1);
                    self.huell_ring[k].schreiben(self.phasen[k].huellkurve(tief));
                    let gehalten = self.spitze_halten[k].schritt(p);
                    p = p.max((e_alt * HUELLKURVE_RAND).min(gehalten));
                }
                let p = p * ziel_kehrwert;
                self.anf_ring[k].schreiben(if p > 1.0 && !ohne_basis { 1.0 - 1.0 / p } else { 0.0 });
                let u = if p > 1.0 { db(p) } else { 0.0 };
                v_db[k] = self.huell_halten[k].schritt(u);
            }
            // 3. Hüllstufe
            let v_max = v_db[0].max(v_db[1]);
            for k in 0..2 {
                let v = v_db[k] + (v_max - v_db[k]) * link_r;
                let s = self.huell.schritt(k, v);
                self.huell_ring_g[k].schreiben(if s > 0.0 { (-s * (std::f64::consts::LN_10 / 20.0)).exp() } else { 1.0 });
                if nach_an {
                    let b = self.nach.schritt(k, v - s);
                    self.nach_faktor[k] = if b > 0.0 { (b * (std::f64::consts::LN_10 / 20.0)).exp() } else { 1.0 };
                }
            }

            // 4. hoch tasten (Stereo-gepaart, SIMD-FIR)
            let mut oben = [[0.0f64; 2]; KASKADE_FAKTOR];
            let mut oben_sc = [[0.0f64; 2]; KASKADE_FAKTOR];
            if stufen > 0 {
                self.hoch.schritt(x, stufen, &mut oben);
                if sc.is_some() {
                    self.hoch_sc.schritt(key, stufen, &mut oben_sc);
                }
            } else {
                oben[0] = x;
                oben_sc[0] = key;
            }
            // Anforderung der Basisrate am Detektor und Hüllstufe an der Verstärkung
            let mut anf_basis = [0.0f64; 2];
            let mut huell = [[1.0f64; 3]; 2];
            for k in 0..2 {
                anf_basis[k] = self.anf_ring[k].alt(anf_verzug);
                if n > 1 {
                    anf_basis[k] = anf_basis[k].max(self.anf_ring[k].alt(anf_verzug - 1)).max(self.anf_ring[k].alt(anf_verzug - 2));
                }
                huell[k] = [self.huell_ring_g[k].alt(lage.huell_verzug + 1), self.huell_ring_g[k].alt(lage.huell_verzug), self.huell_ring_g[k].alt(lage.huell_verzug - 1)];
            }
            // 5. hohe Rate: Transientenstufe, Minimum mit der Hüllstufe, Verstärkung
            let inv_n = 1.0 / n as f64;
            let mut g_min = [1.0f64; 2];
            let koppeln = kopplung_nur_rest && link_t > 0.0;
            let huell_eins = huell[0][0] == 1.0 && huell[0][1] == 1.0 && huell[0][2] == 1.0
                && huell[1][0] == 1.0 && huell[1][1] == 1.0 && huell[1][2] == 1.0;
            let d_pos = [huell[0][2] - huell[0][1], huell[1][2] - huell[1][1]];
            let d_neg = [huell[0][0] - huell[0][1], huell[1][0] - huell[1][1]];
            for j in 0..n {
                self.oben.schreiben(oben[j]);
                let schluessel = if sc.is_some() {
                    self.oben_sc.schreiben(oben_sc[j]);
                    self.oben_sc.alt(det_verzug)
                } else {
                    self.oben.alt(det_verzug)
                };
                let p0 = schluessel[0].abs() * ziel_kehrwert;
                let p1 = schluessel[1].abs() * ziel_kehrwert;
                let m0 = if p0 > 1.0 { 1.0 - 1.0 / p0 } else { 0.0 }.max(anf_basis[0]);
                let m1 = if p1 > 1.0 { 1.0 - 1.0 / p1 } else { 0.0 }.max(anf_basis[1]);
                let g_huell = if huell_eins {
                    [1.0, 1.0]
                } else {
                    let lage_bruch = j as f64 * inv_n - lage.huell_bruch;
                    if lage_bruch >= 0.0 {
                        [huell[0][1] + d_pos[0] * lage_bruch, huell[1][1] + d_pos[1] * lage_bruch]
                    } else {
                        let b = -lage_bruch;
                        [huell[0][1] + d_neg[0] * b, huell[1][1] + d_neg[1] * b]
                    }
                };
                let sig = self.oben.alt(lage.abgriff);
                let g = if m0 == 0.0 && m1 == 0.0 && self.trans_aktiv_rest == 0 {
                    g_huell
                } else {
                    let (mk0, mk1) = if link_t == 0.0 {
                        (m0, m1)
                    } else if !kopplung_nur_rest {
                        (m0 + (m0.max(m1) - m0) * link_t, m1 + (m1.max(m0) - m1) * link_t)
                    } else {
                        // Exakte Bedingung `1 - m < g_huell` spart alle 64 Divisionen/Sample im Release bei 32× OS
                        let r0 = if koppeln && 1.0 - m0 < g_huell[0] { 1.0 - (1.0 - m0) / g_huell[0] } else { 0.0 };
                        let r1 = if koppeln && 1.0 - m1 < g_huell[1] { 1.0 - (1.0 - m1) / g_huell[1] } else { 0.0 };
                        let g0 = if r1 > 0.0 { 1.0 - g_huell[0] * (1.0 - r1) } else { 0.0 };
                        let g1 = if r0 > 0.0 { 1.0 - g_huell[1] * (1.0 - r0) } else { 0.0 };
                        (m0 + (m0.max(g0) - m0) * link_t, m1 + (m1.max(g1) - m1) * link_t)
                    };
                    let g_t = if mk0 > 0.0 || mk1 > 0.0 {
                        self.trans_aktiv_rest = trans_aktiv_voll;
                        let h = [self.trans_halten[0].schritt(mk0), self.trans_halten[1].schritt(mk1)];
                        let v = self.trans_glatt.schritt(h);
                        [1.0 - v[0], 1.0 - v[1]]
                    } else if self.trans_aktiv_rest > 0 {
                        self.trans_aktiv_rest -= 1;
                        let h = [self.trans_halten[0].schritt(0.0), self.trans_halten[1].schritt(0.0)];
                        let v = self.trans_glatt.schritt(h);
                        if self.trans_aktiv_rest == 0 {
                            self.trans_halten[0].zuruecksetzen();
                            self.trans_halten[1].zuruecksetzen();
                            self.trans_glatt.fuellen([0.0; 2]);
                        }
                        [1.0 - v[0], 1.0 - v[1]]
                    } else {
                        [1.0, 1.0]
                    };
                    [g_t[0].min(g_huell[0]), g_t[1].min(g_huell[1])]
                };
                g_min[0] = g_min[0].min(g[0]);
                g_min[1] = g_min[1].min(g[1]);
                oben[j] = [sig[0] * g[0], sig[1] * g[1]];
            }
            // 6. herunter tasten, Wachstufe, Deckel, Dither
            let deckel = self.deckel.weiter();
            let einheit = self.einheit_mix.weiter();
            let differenz = self.differenz_mix.weiter();
            let unten = if stufen > 0 { self.runter.schritt(&oben, stufen) } else { oben[0] };
            let mut y = [0.0f64; 2];
            let mut tp_aus = [0.0f64; 2];
            for k in 0..2 {
                let (w, p) = self.wache[k].schritt(unten[k], wachart, ziel);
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
            let out_l = aus[0] as f32;
            let out_r = aus[1] as f32;
            l[i] = out_l;
            r[i] = out_r;

            // 8. Messung am Ausgang vor 1:1 und Differenz (linear akkumulieren; `log10` nur am Eimer-/Blockende!)
            if !pause {
                self.lautheit.schritt(y[0], y[1]);
            }
            for k in 0..2 {
                block_tp[k] = block_tp[k].max(tp_aus[k]);
                block_sp[k] = block_sp[k].max(y[k].abs());
                block_ein[k] = block_ein[k].max(ein[k].abs());
            }
            let g_beide = g_min[0].min(g_min[1]);
            letzte_g = g_min;
            block_g_min = block_g_min.min(g_beide);
            let ein_beide = ein[0].abs().max(ein[1].abs()) as f32;
            let aus_beide = if tp { tp_aus[0].max(tp_aus[1]) } else { y[0].abs().max(y[1].abs()) } as f32;
            self.eimer[0] = self.eimer[0].max(ein_beide);
            self.eimer[1] = self.eimer[1].max(aus_beide);
            self.eimer_g_min = self.eimer_g_min.min(g_beide);
            self.eimer_roh = self.eimer_roh.max(ein_roh);
            self.eimer_zaehler += 1;
            if self.eimer_zaehler >= self.eimer_laenge {
                let w = self.lautheit.werte();
                let m_db = if self.eimer_g_min < 1.0 { -db(self.eimer_g_min) as f32 } else { 0.0 };
                az.verlauf.schieben(VerlaufPunkt { ein: self.eimer[0], aus: self.eimer[1], minderung_db: m_db, lufs: w.momentan, lufs_kurzzeit: w.kurzzeit, lufs_integriert: w.integriert, ein_roh: self.eimer_roh });
                self.eimer_zaehler = 0;
                self.eimer = [0.0; 2];
                self.eimer_g_min = 1.0;
                self.eimer_roh = 0.0;
            }
            self.alt_eimer[0] = self.alt_eimer[0].max(ein_beide);
            self.alt_eimer[1] = self.alt_eimer[1].max(aus_beide);
            self.alt_eimer_g_min = self.alt_eimer_g_min.min(g_beide);
            self.alt_eimer_zaehler += 1;
            if self.alt_eimer_zaehler >= self.alt_eimer_laenge {
                let m_db = if self.alt_eimer_g_min < 1.0 { -db(self.alt_eimer_g_min) as f32 } else { 0.0 };
                anzeige.limiter_verlauf.schieben(self.alt_eimer[0], self.alt_eimer[1], m_db);
                self.alt_eimer_zaehler = 0;
                self.alt_eimer = [0.0; 2];
                self.alt_eimer_g_min = 1.0;
            }

            // Übergang in den O(1)-Stille-Schnellpfad auf exaktem Sample-Index (blockgrößen-invariant)
            if dither_skala.is_none() && l_raw == 0.0 && r_raw == 0.0 && sc_zero && out_l == 0.0 && out_r == 0.0 && g_beide == 1.0 {
                self.stille_proben += 1;
                if self.stille_proben >= stille_schwelle && self.rampen_ruhen() && self.zustand_still() {
                    self.filter_leise_leeren();
                    self.hat_signal = false;
                    self.stille_proben = 0;
                    i += 1;
                    if i < n_block {
                        let mut still_bis = n_block;
                        for j in i..n_block {
                            let sc_s = match sc {
                                Some([a, b]) => a[j] == 0.0 && b[j] == 0.0,
                                None => true,
                            };
                            if l[j] != 0.0 || r[j] != 0.0 || !sc_s {
                                still_bis = j;
                                break;
                            }
                        }
                        if still_bis > i {
                            self.stille_vorruecken(still_bis - i, pause, anzeige);
                            l[i..still_bis].fill(0.0);
                            r[i..still_bis].fill(0.0);
                            letzte_g = [1.0; 2];
                            i = still_bis;
                        }
                        if i < n_block {
                            self.hat_signal = true;
                        }
                    }
                    continue;
                }
            } else {
                self.stille_proben = 0;
            }
            i += 1;
        }

        self.anzeige_schreiben(anzeige, n, sc.is_some(), block_g_min, letzte_g, block_tp, block_sp, block_ein);
    }

    fn zuruecksetzen(&mut self) {
        self.dc = [DcHp::default(); 2];
        self.dc_sc = [DcHp::default(); 2];
        self.hoch.zuruecksetzen();
        self.runter.zuruecksetzen();
        self.hoch_sc.zuruecksetzen();
        self.oben.fuellen([0.0; 2]);
        self.oben_sc.fuellen([0.0; 2]);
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
            self.trans_halten[k].zuruecksetzen();
            self.wache[k].zuruecksetzen();
            self.ein_ring[k].fuellen(0.0);
            self.dither_z[k].zuruecksetzen();
        }
        self.trans_glatt.fuellen([0.0; 2]);
        self.trans_aktiv_rest = 0;
        self.roh_ring.fuellen(0.0);
        self.eimer_roh = 0.0;
        self.huell.zuruecksetzen();
        self.nach.zuruecksetzen();
        self.lautheit.alles_zuruecksetzen();
        self.wahre_spitze_hoechst = 0.0;
        self.spitze_hoechst = 0.0;
        self.minderung_hoechst = 0.0;
        self.eimer_zaehler = 0;
        self.eimer = [0.0; 2];
        self.eimer_g_min = 1.0;
        self.alt_eimer_zaehler = 0;
        self.alt_eimer = [0.0; 2];
        self.alt_eimer_g_min = 1.0;
        self.hat_signal = false;
        self.stille_proben = 0;
    }
}
