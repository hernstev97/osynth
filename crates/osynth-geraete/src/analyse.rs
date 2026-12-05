//! OSYNTH Analyse (`OSY-111`): Echtzeit-DSP-Kern (Zero-Alloc, 64-Bit, bitgenaues Pass-Through in
//! `Stereo`) und deterministische UI-Analyse-Rechner (Mid/Side-FFT, Spektrogramm, Oszilloskop).
//!
//! ## Echtzeit-Vertrag (Audio-Thread)
//! * **Keine** FFT, **kein** Spektrogramm, **keine** Grafik und **keine** Speicherreservierung
//!   (`assert_no_alloc`) im Audio-Thread.
//! * `Analyse::prozess` schreibt saubere Pre-Abhör-Stereosamples lockfrei in [`StereoAbgriff`],
//!   speist den geteilten ITU-R-BS.1770-4-/EBU-R128-Kern ([`crate::limiter::lautheit::Lautheitsmesser`]),
//!   den 4×-True-Peak-Detektor ([`crate::limiter::spitzen::Zwischenspitze`]) sowie die geglättete
//!   Phasenkorrelation und L/C/R-Balance.
//! * Im Abhörmodus [`AnalyseAbhoeren::Stereo`] bleibt jedes endliche Sample **bitgenau unverändert**
//!   (`aus == ein`). `Mono`, `Mid` und `Side` blenden über eine 5-ms-Rampe knackfrei um.
//!
//! ## Kennzeichnung nach `AGENTS.md`
//! * (B) ITU-R BS.1770-4 / EBU R128 K-Bewertung, Gating & LRA: geteilt aus `limiter/lautheit.rs`.
//! * (B) ITU-R BS.1770-4 Anhang 2 True Peak (4× Polyphasen-FIR + Sinc): geteilt aus `limiter/spitzen.rs`.
//! * (B) M/S-Matrix & Single-Complex-FFT-Zerlegung für reelle Stereopaare (`L`, `R`, `M`, `S`).
//! * (B) Phasenkorrelation `E[L·R] / sqrt(E[L²]·E[R²])` und RMS-Balance `(R−L)/(R+L)` (τ = 120 ms).
use crate::bausteine::denormal::Schutz;
use crate::bausteine::glaettung::Rampe;
use crate::limiter::lautheit::{KEINE, Lautheitsmesser};
use crate::limiter::spitzen::Zwischenspitze;
use crate::{Anzeige, AtomF32, Geraet};
use osynth_modell::analyse::{
    AnalyseAbhoeren, OszilloskopModus, OszilloskopTeilung, SpektrogrammQuelle, SpektrumGlaettung,
    analyse_param,
};
use rustfft::num_complex::Complex32;
use rustfft::{Fft, FftPlanner};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

/// Länge des lockfreien Stereo-Ringpuffers (Zweierpotenz = 2¹⁸ ≈ 5,46 s bei 48 kHz).
/// Reicht für 16384-Punkte-FFT, 2-Takte-Tempo-Sync bis unter 90 BPM und flüssige Streams.
pub const STEREO_ABGRIFF_LAENGE: usize = 262_144;

/// Anzahl der Verlaufspunkte im Loudness-History-Ring (60 s bei 10 Hz).
pub const LAUTHEIT_VERLAUF_N: usize = 600;

/// Unterer Pegelrand des Spektrum-Analyzers in dBFS.
pub const SPEKTRUM_BODEN_DB: f32 = -120.0;

const ABHOER_RAMPE_S: f64 = 0.005;
const KORR_TAU_S: f64 = 0.120;
const AKTIV_SCHWELLE: f64 = 1.0e-6;

// ---------------------------------------------------------------------------
// Lockfreier Stereo-Ringpuffer (Audio-Thread schreibt, Oberfläche liest)
// ---------------------------------------------------------------------------

/// Lockfreier Stereo-Ringpuffer für OSYNTH Analyse (`L` und `R` getrennt).
/// Bei anderen Geräten leer (`0` Bytes Speicher).
pub struct StereoAbgriff {
    l: Box<[AtomicU32]>,
    r: Box<[AtomicU32]>,
    stand: AtomicU64,
}

impl StereoAbgriff {
    pub fn neu(aktiv: bool) -> Self {
        if !aktiv {
            return StereoAbgriff { l: Box::new([]), r: Box::new([]), stand: AtomicU64::new(0) };
        }
        let l: Box<[AtomicU32]> = (0..STEREO_ABGRIFF_LAENGE).map(|_| AtomicU32::new(0)).collect();
        let r: Box<[AtomicU32]> = (0..STEREO_ABGRIFF_LAENGE).map(|_| AtomicU32::new(0)).collect();
        // Jede 4-KB-Speicherseite bereits außerhalb des Audio-Threads einmalig anfassen
        // (`fetch_xor` verhindert Dead-Store-Eliminierung auf calloc-Nullseiten → 0 RT-Page-Faults!).
        for i in (0..STEREO_ABGRIFF_LAENGE).step_by(1024) {
            l[i].fetch_xor(1, Ordering::SeqCst);
            l[i].fetch_xor(1, Ordering::SeqCst);
            r[i].fetch_xor(1, Ordering::SeqCst);
            r[i].fetch_xor(1, Ordering::SeqCst);
        }
        StereoAbgriff {
            l,
            r,
            stand: AtomicU64::new(0),
        }
    }

    #[inline]
    pub fn ist_aktiv(&self) -> bool {
        !self.l.is_empty()
    }

    /// Anzahl der insgesamt geschriebenen Stereo-Samples (wächst monoton).
    #[inline]
    pub fn stand(&self) -> u64 {
        self.stand.load(Ordering::Acquire)
    }

    /// Audio-Thread: Stereo-Block anhängen (ohne Sperre, ohne Allokation).
    #[inline]
    pub fn schreiben(&self, l_ein: &[f32], r_ein: &[f32]) {
        let cap = self.l.len();
        if cap == 0 {
            return;
        }
        let mask = cap - 1;
        let n = l_ein.len().min(r_ein.len());
        let mut p = self.stand.load(Ordering::Relaxed) as usize;
        for i in 0..n {
            let a = if l_ein[i].is_finite() { l_ein[i] } else { 0.0 };
            let b = if r_ein[i].is_finite() { r_ein[i] } else { 0.0 };
            let idx = p & mask;
            self.l[idx].store(a.to_bits(), Ordering::Relaxed);
            self.r[idx].store(b.to_bits(), Ordering::Relaxed);
            p = p.wrapping_add(1);
        }
        self.stand.fetch_add(n as u64, Ordering::Release);
    }

    /// Oberfläche: die neuesten `ziel_l.len().min(ziel_r.len())` Stereo-Samples (ältestes zuerst).
    pub fn lesen(&self, ziel_l: &mut [f32], ziel_r: &mut [f32]) {
        let cap = self.l.len();
        let len = ziel_l.len().min(ziel_r.len());
        if cap == 0 || len == 0 {
            ziel_l[..len].fill(0.0);
            ziel_r[..len].fill(0.0);
            return;
        }
        let mask = cap - 1;
        let ende = self.stand() as usize;
        let n = len.min(cap);
        let leer = len - n;
        ziel_l[..leer].fill(0.0);
        ziel_r[..leer].fill(0.0);
        let start = ende.wrapping_sub(n);
        for i in 0..n {
            let idx = start.wrapping_add(i) & mask;
            ziel_l[leer + i] = f32::from_bits(self.l[idx].load(Ordering::Relaxed));
            ziel_r[leer + i] = f32::from_bits(self.r[idx].load(Ordering::Relaxed));
        }
    }

    /// Oberfläche: alle neuen Samples seit `ab_stand` (höchstens `max_n`) in `ziel_l`/`ziel_r`
    /// kopieren (ältestes zuerst). Liefert den neuen Stand.
    pub fn lesen_ab(&self, ab_stand: u64, ziel_l: &mut Vec<f32>, ziel_r: &mut Vec<f32>, max_n: usize) -> u64 {
        ziel_l.clear();
        ziel_r.clear();
        let cap = self.l.len();
        let ende = self.stand();
        if cap == 0 || ende <= ab_stand || max_n == 0 {
            return ende;
        }
        let diff = (ende - ab_stand).min(cap as u64).min(max_n as u64) as usize;
        let start = (ende as usize).wrapping_sub(diff);
        let mask = cap - 1;
        ziel_l.reserve(diff);
        ziel_r.reserve(diff);
        for i in 0..diff {
            let idx = start.wrapping_add(i) & mask;
            ziel_l.push(f32::from_bits(self.l[idx].load(Ordering::Relaxed)));
            ziel_r.push(f32::from_bits(self.r[idx].load(Ordering::Relaxed)));
        }
        ende
    }
}

// ---------------------------------------------------------------------------
// Lockfreier Loudness-Verlauf (60 s bei 10 Hz)
// ---------------------------------------------------------------------------

/// Ein Verlaufspunkt der Lautheitsmessung (Momentary, Short-Term, Integrated in LUFS).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LautheitPunkt {
    pub momentan: f32,
    pub kurzzeit: f32,
    pub integriert: f32,
}

impl Default for LautheitPunkt {
    fn default() -> Self {
        LautheitPunkt { momentan: KEINE, kurzzeit: KEINE, integriert: KEINE }
    }
}

/// Lockfreier Ringpuffer für den 60-Sekunden-Loudness-Verlauf (10 Hz).
pub struct LautheitVerlauf {
    momentan: Box<[AtomF32]>,
    kurzzeit: Box<[AtomF32]>,
    integriert: Box<[AtomF32]>,
    zeiger: AtomicU64,
}

impl LautheitVerlauf {
    fn neu(aktiv: bool) -> Self {
        if !aktiv {
            return LautheitVerlauf {
                momentan: Box::new([]),
                kurzzeit: Box::new([]),
                integriert: Box::new([]),
                zeiger: AtomicU64::new(0),
            };
        }
        let feld = || (0..LAUTHEIT_VERLAUF_N).map(|_| AtomF32::neu(KEINE)).collect();
        LautheitVerlauf { momentan: feld(), kurzzeit: feld(), integriert: feld(), zeiger: AtomicU64::new(0) }
    }

    #[inline]
    pub fn schieben(&self, m: f32, s: f32, i: f32) {
        let cap = self.momentan.len();
        if cap == 0 {
            return;
        }
        let n = self.zeiger.load(Ordering::Relaxed);
        let slot = (n % cap as u64) as usize;
        self.momentan[slot].setzen(m);
        self.kurzzeit[slot].setzen(s);
        self.integriert[slot].setzen(i);
        self.zeiger.store(n.wrapping_add(1), Ordering::Release);
    }

    #[inline]
    pub fn leeren(&self) {
        for p in self.momentan.iter() {
            p.setzen(KEINE);
        }
        for p in self.kurzzeit.iter() {
            p.setzen(KEINE);
        }
        for p in self.integriert.iter() {
            p.setzen(KEINE);
        }
        self.zeiger.store(0, Ordering::Release);
    }

    /// Kopiert die letzten `ziel.len()` Punkte in zeitlicher Reihenfolge (alt → neu).
    pub fn lesen(&self, ziel: &mut [LautheitPunkt]) {
        let cap = self.momentan.len() as u64;
        let ende = self.zeiger.load(Ordering::Acquire);
        let n = ziel.len() as u64;
        for (idx, z) in ziel.iter_mut().enumerate() {
            let nr = (ende + idx as u64).checked_sub(n);
            *z = match nr {
                Some(k) if cap > 0 && ende - k <= cap => {
                    let s = (k % cap) as usize;
                    LautheitPunkt {
                        momentan: self.momentan[s].lesen(),
                        kurzzeit: self.kurzzeit[s].lesen(),
                        integriert: self.integriert[s].lesen(),
                    }
                }
                _ => LautheitPunkt::default(),
            };
        }
    }

    #[inline]
    pub fn stand(&self) -> u64 {
        self.zeiger.load(Ordering::Acquire)
    }
}

// ---------------------------------------------------------------------------
// Geteilte Anzeige-Struktur (Audio-Thread → Oberfläche)
// ---------------------------------------------------------------------------

/// Anzeige-Daten von OSYNTH Analyse (`OSY-111`). Hängt als Feld `analyse` an [`Anzeige`].
/// Bei allen anderen Geräten allokieren die Ringpuffer 0 Bytes.
pub struct AnalyseAnzeige {
    /// Stereo-Ringpuffer (`L`/`R`) für Spektrum, Spektrogramm, Goniometer & Oszilloskop
    pub abgriff: StereoAbgriff,
    /// 60-Sekunden-Verlauf der Loudness-Messung (10 Hz)
    pub verlauf: LautheitVerlauf,
    /// Momentary Loudness (400 ms, LUFS)
    pub lufs_momentan: AtomF32,
    /// Short-Term Loudness (3 s, LUFS)
    pub lufs_kurzzeit: AtomF32,
    /// Integrated Loudness mit absolutem & relativem Gating (LUFS)
    pub lufs_integriert: AtomF32,
    /// Höchstwert Momentary seit Reset (LUFS)
    pub lufs_momentan_max: AtomF32,
    /// Höchstwert Short-Term seit Reset (LUFS)
    pub lufs_kurzzeit_max: AtomF32,
    /// Loudness Range LRA (LU)
    pub lra_lu: AtomF32,
    /// LRA-Grenzen (10. und 95. Perzentil, LUFS)
    pub lra_von: AtomF32,
    pub lra_bis: AtomF32,
    /// Dauer der Messung seit Reset (Sekunden)
    pub mess_sekunden: AtomF32,
    /// True Peak (4× BS.1770-4 Anhang 2) je Kanal im aktuellen Block (dBTP)
    pub tp_db: [AtomF32; 2],
    /// Höchster True Peak je Kanal seit Reset (dBTP)
    pub tp_max_db: [AtomF32; 2],
    /// Höchster True Peak Stereo gesamt seit Reset (dBTP)
    pub tp_hoechst_db: AtomF32,
    /// Sample-Spitze je Kanal im aktuellen Block (dBFS)
    pub spitze_db: [AtomF32; 2],
    /// Geglättete Phasenkorrelation (−1 … +1)
    pub korrelation: AtomF32,
    /// L/C/R-RMS-Balance (−1 = nur L, 0 = Mitte, +1 = nur R)
    pub balance: AtomF32,
    /// Geglätteter RMS-Pegel L/R (linear)
    pub rms: [AtomF32; 2],
    /// Transport-Tempo in BPM (für Tempo-Sync-Oszilloskop)
    pub bpm: AtomF32,
    /// Spielt der Transport gerade?
    pub transport_spielt: AtomicBool,
    /// Schlag-Position (f64-Bits) am Ende des zuletzt geschriebenen Blocks
    pub ende_schlag_bits: AtomicU64,
    /// Zähler, der nur bei nicht-stillem Audio (> −120 dBFS) wächst (für 0-Hz-Idle)
    pub audio_aktiv_stand: AtomicU64,
    /// Liegt im letzten Block hörbares Signal an?
    pub signal_aktiv: AtomicBool,
    /// Aktiver Abhörmodus im Audio-Thread (`AnalyseAbhoeren as u32`)
    pub abhoeren_aktiv: AtomicU32,
    /// Oberfläche: Loudness-Integration pausieren
    pub lautheit_pause: AtomicBool,
    /// Rücksetz-Zähler (Oberfläche erhöht → Audio-Thread setzt Loudness & True Peak Max zurück)
    ruecksetzen: AtomicU32,
}

impl AnalyseAnzeige {
    pub(crate) fn neu(aktiv: bool) -> Self {
        let k = || AtomF32::neu(KEINE);
        AnalyseAnzeige {
            abgriff: StereoAbgriff::neu(aktiv),
            verlauf: LautheitVerlauf::neu(aktiv),
            lufs_momentan: k(),
            lufs_kurzzeit: k(),
            lufs_integriert: k(),
            lufs_momentan_max: k(),
            lufs_kurzzeit_max: k(),
            lra_lu: AtomF32::neu(0.0),
            lra_von: k(),
            lra_bis: k(),
            mess_sekunden: AtomF32::neu(0.0),
            tp_db: [k(), k()],
            tp_max_db: [k(), k()],
            tp_hoechst_db: k(),
            spitze_db: [k(), k()],
            korrelation: AtomF32::neu(0.0),
            balance: AtomF32::neu(0.0),
            rms: [AtomF32::neu(0.0), AtomF32::neu(0.0)],
            bpm: AtomF32::neu(120.0),
            transport_spielt: AtomicBool::new(false),
            ende_schlag_bits: AtomicU64::new(0.0f64.to_bits()),
            audio_aktiv_stand: AtomicU64::new(0),
            signal_aktiv: AtomicBool::new(false),
            abhoeren_aktiv: AtomicU32::new(0),
            lautheit_pause: AtomicBool::new(false),
            ruecksetzen: AtomicU32::new(0),
        }
    }

    /// Oberfläche: Loudness-Integration, LRA, True-Peak-Hold und Verlauf zurücksetzen.
    pub fn zuruecksetzen(&self) {
        self.ruecksetzen.fetch_add(1, Ordering::Release);
    }

    #[inline]
    pub fn ruecksetz_stand(&self) -> u32 {
        self.ruecksetzen.load(Ordering::Acquire)
    }

    #[inline]
    pub fn ende_schlag(&self) -> f64 {
        f64::from_bits(self.ende_schlag_bits.load(Ordering::Acquire))
    }
}

// ---------------------------------------------------------------------------
// Echtzeit-Gerät OSYNTH Analyse (Zero-Alloc im Audio-Thread)
// ---------------------------------------------------------------------------

#[inline]
fn lin_zu_db_f32(x: f64) -> f32 {
    if x > 1.0e-10 { (20.0 * x.log10()) as f32 } else { KEINE }
}

/// Das Echtzeit-Audio-Gerät OSYNTH Analyse (`OSY-111`).
pub struct Analyse {
    sr: f64,
    abhoeren: AnalyseAbhoeren,
    m_gain: Rampe,
    s_gain: Rampe,
    lautheit: Lautheitsmesser,
    tp: [Zwischenspitze; 2],
    tp_max_lin: [f64; 2],
    korr_alpha: f64,
    korr_lr: f64,
    korr_ll: f64,
    korr_rr: f64,
    bpm: f64,
    spielt: bool,
    block_schlag: f64,
    ruecksetz_gesehen: u32,
    verlauf_zaehler: usize,
}

impl Analyse {
    pub fn neu(abtastrate: f64, _max_block: usize) -> Self {
        let sr = abtastrate.max(1000.0);
        let korr_alpha = 1.0 - (-1.0 / (KORR_TAU_S * sr)).exp();
        Analyse {
            sr,
            abhoeren: AnalyseAbhoeren::Stereo,
            m_gain: Rampe::neu(1.0, ABHOER_RAMPE_S, sr),
            s_gain: Rampe::neu(1.0, ABHOER_RAMPE_S, sr),
            lautheit: Lautheitsmesser::neu(sr),
            tp: [Zwischenspitze::neu(), Zwischenspitze::neu()],
            tp_max_lin: [0.0; 2],
            korr_alpha,
            korr_lr: 0.0,
            korr_ll: 0.0,
            korr_rr: 0.0,
            bpm: 120.0,
            spielt: false,
            block_schlag: 0.0,
            ruecksetz_gesehen: 0,
            verlauf_zaehler: 0,
        }
    }

    fn abhoeren_ziele(m: AnalyseAbhoeren) -> (f64, f64) {
        match m {
            AnalyseAbhoeren::Stereo => (1.0, 1.0),
            AnalyseAbhoeren::Mono | AnalyseAbhoeren::Mid => (1.0, 0.0),
            AnalyseAbhoeren::Side => (0.0, 1.0),
        }
    }

    fn messung_zuruecksetzen(&mut self, az: &AnalyseAnzeige) {
        self.lautheit.zuruecksetzen();
        self.tp[0].zuruecksetzen();
        self.tp[1].zuruecksetzen();
        self.tp_max_lin = [0.0; 2];
        self.verlauf_zaehler = 0;
        az.verlauf.leeren();
        az.lufs_momentan.setzen(KEINE);
        az.lufs_kurzzeit.setzen(KEINE);
        az.lufs_integriert.setzen(KEINE);
        az.lufs_momentan_max.setzen(KEINE);
        az.lufs_kurzzeit_max.setzen(KEINE);
        az.lra_lu.setzen(0.0);
        az.lra_von.setzen(KEINE);
        az.lra_bis.setzen(KEINE);
        az.mess_sekunden.setzen(0.0);
        az.tp_max_db[0].setzen(KEINE);
        az.tp_max_db[1].setzen(KEINE);
        az.tp_hoechst_db.setzen(KEINE);
    }
}

impl Geraet for Analyse {
    fn parameter(&mut self, id: u32, wert: f64) {
        if id == analyse_param::ABHOEREN && wert.is_finite() {
            let neu = AnalyseAbhoeren::aus_index(wert.round() as usize);
            self.abhoeren = neu;
            let (mg, sg) = Self::abhoeren_ziele(neu);
            self.m_gain.ziel(mg);
            self.s_gain.ziel(sg);
        }
    }

    fn einrasten(&mut self) {
        let (mg, sg) = Self::abhoeren_ziele(self.abhoeren);
        self.m_gain.ziel(mg);
        self.s_gain.ziel(sg);
        self.m_gain.einrasten();
        self.s_gain.einrasten();
    }

    fn transport(&mut self, bpm: f64, spielt: bool, schlag: f64) {
        if bpm.is_finite() && bpm > 0.0 {
            self.bpm = bpm.clamp(20.0, 999.0);
        }
        self.spielt = spielt;
        if schlag.is_finite() {
            self.block_schlag = schlag;
        }
    }

    fn prozess(&mut self, l: &mut [f32], r: &mut [f32], _sidechain: Option<[&[f32]; 2]>, anzeige: &Anzeige) {
        let _schutz = Schutz::an();
        let n = l.len().min(r.len());
        let az = &anzeige.analyse;

        let stand = az.ruecksetz_stand();
        if stand != self.ruecksetz_gesehen {
            self.ruecksetz_gesehen = stand;
            self.messung_zuruecksetzen(az);
        }

        let pause = az.lautheit_pause.load(Ordering::Relaxed);
        let bitgenau_stereo = self.abhoeren == AnalyseAbhoeren::Stereo
            && !self.m_gain.laeuft()
            && !self.s_gain.laeuft();
        let alpha = self.korr_alpha;
        let ring_cap = az.abgriff.l.len();
        let ring_mask = ring_cap.saturating_sub(1);
        let mut ring_pos = az.abgriff.stand.load(Ordering::Relaxed) as usize;

        let mut block_sp = [0.0f64; 2];
        let mut block_tp = [0.0f64; 2];

        for i in 0..n {
            let l_ok = l[i].is_finite();
            let r_ok = r[i].is_finite();
            let xl = if l_ok { l[i] as f64 } else { 0.0 };
            let xr = if r_ok { r[i] as f64 } else { 0.0 };

            // 1. Pre-Abhör-Signal in lockfreien Stereo-Ringpuffer schreiben
            if ring_cap > 0 {
                let slot = ring_pos & ring_mask;
                az.abgriff.l[slot].store((xl as f32).to_bits(), Ordering::Relaxed);
                az.abgriff.r[slot].store((xr as f32).to_bits(), Ordering::Relaxed);
                ring_pos = ring_pos.wrapping_add(1);
            }

            // 2. Sample-Spitze & True Peak (ITU-R BS.1770-4 Anhang 2, 4× + Sinc)
            block_sp[0] = block_sp[0].max(xl.abs());
            block_sp[1] = block_sp[1].max(xr.abs());
            block_tp[0] = block_tp[0].max(self.tp[0].schritt(xl));
            block_tp[1] = block_tp[1].max(self.tp[1].schritt(xr));

            // 3. Phasenkorrelation & RMS-Balance (64-Bit, τ = 120 ms)
            self.korr_lr += alpha * (xl * xr - self.korr_lr);
            self.korr_ll += alpha * (xl * xl - self.korr_ll);
            self.korr_rr += alpha * (xr * xr - self.korr_rr);

            // 4. ITU-R BS.1770-4 / EBU R128 Lautheit (geteilt aus limiter/lautheit.rs)
            if !pause && self.lautheit.schritt(xl, xr) {
                let w = self.lautheit.werte();
                az.lufs_momentan.setzen(w.momentan);
                az.lufs_kurzzeit.setzen(w.kurzzeit);
                az.lufs_integriert.setzen(w.integriert);
                az.lufs_momentan_max.setzen(w.momentan_max);
                az.lufs_kurzzeit_max.setzen(w.kurzzeit_max);
                az.lra_lu.setzen(w.bereich_lu);
                az.lra_von.setzen(w.bereich_von);
                az.lra_bis.setzen(w.bereich_bis);
                az.mess_sekunden.setzen(w.sekunden);
                self.verlauf_zaehler += 1;
                if self.verlauf_zaehler >= 10 {
                    self.verlauf_zaehler = 0;
                    az.verlauf.schieben(w.momentan, w.kurzzeit, w.integriert);
                }
            }

            // 5. Ausgang: Stereo = bitgenau unverändert (nur NaN/Inf heilen); sonst Abhörmatrix
            if bitgenau_stereo {
                if !l_ok {
                    l[i] = 0.0;
                }
                if !r_ok {
                    r[i] = 0.0;
                }
            } else {
                let mg = self.m_gain.weiter();
                let sg = self.s_gain.weiter();
                let m = 0.5 * (xl + xr);
                let s = 0.5 * (xl - xr);
                let ol = m * mg + s * sg;
                let or = m * mg - s * sg;
                l[i] = if ol.is_finite() { ol as f32 } else { 0.0 };
                r[i] = if or.is_finite() { or as f32 } else { 0.0 };
            }
        }

        if ring_cap > 0 && n > 0 {
            az.abgriff.stand.fetch_add(n as u64, Ordering::Release);
        }

        // Selbstheilung Korrelations-Zustand
        if !self.korr_lr.is_finite() || !self.korr_ll.is_finite() || !self.korr_rr.is_finite() {
            self.korr_lr = 0.0;
            self.korr_ll = 0.0;
            self.korr_rr = 0.0;
        }
        let nenner = (self.korr_ll.max(0.0) * self.korr_rr.max(0.0)).sqrt();
        let korr = if nenner > 1.0e-18 {
            (self.korr_lr / nenner).clamp(-1.0, 1.0) as f32
        } else {
            0.0
        };
        let rms_l = self.korr_ll.max(0.0).sqrt();
        let rms_r = self.korr_rr.max(0.0).sqrt();
        let rms_sum = rms_l + rms_r;
        let bal = if rms_sum > 1.0e-9 {
            ((rms_r - rms_l) / rms_sum).clamp(-1.0, 1.0) as f32
        } else {
            0.0
        };

        for k in 0..2 {
            self.tp_max_lin[k] = self.tp_max_lin[k].max(block_tp[k]);
            az.spitze_db[k].setzen(lin_zu_db_f32(block_sp[k]));
            az.tp_db[k].setzen(lin_zu_db_f32(block_tp[k]));
            az.tp_max_db[k].setzen(lin_zu_db_f32(self.tp_max_lin[k]));
        }
        az.tp_hoechst_db.setzen(lin_zu_db_f32(self.tp_max_lin[0].max(self.tp_max_lin[1])));
        az.korrelation.setzen(korr);
        az.balance.setzen(bal);
        az.rms[0].setzen(rms_l as f32);
        az.rms[1].setzen(rms_r as f32);
        anzeige.korrelation.setzen(korr);

        // Transport-Schnappschuss (exakte Schlag-Position am Blockende für Tempo-Sync-Oszilloskop)
        let ende_schlag = if self.spielt {
            self.block_schlag + (n as f64 / self.sr) * (self.bpm / 60.0)
        } else {
            self.block_schlag
        };
        self.block_schlag = ende_schlag;
        az.bpm.setzen(self.bpm as f32);
        az.transport_spielt.store(self.spielt, Ordering::Relaxed);
        az.ende_schlag_bits.store(ende_schlag.to_bits(), Ordering::Release);
        az.abhoeren_aktiv.store(self.abhoeren as u32, Ordering::Relaxed);

        let block_max = block_sp[0].max(block_sp[1]);
        let aktiv = block_max > AKTIV_SCHWELLE;
        az.signal_aktiv.store(aktiv, Ordering::Relaxed);
        if aktiv {
            az.audio_aktiv_stand.fetch_add(1, Ordering::Release);
        }
    }

    fn zuruecksetzen(&mut self) {
        self.lautheit.alles_zuruecksetzen();
        self.tp[0].zuruecksetzen();
        self.tp[1].zuruecksetzen();
        self.tp_max_lin = [0.0; 2];
        self.korr_lr = 0.0;
        self.korr_ll = 0.0;
        self.korr_rr = 0.0;
        self.verlauf_zaehler = 0;
    }
}

// ---------------------------------------------------------------------------
// UI-seitige Analyse-Rechner (Mid/Side-FFT, Spektrogramm, Oszilloskop)
// ---------------------------------------------------------------------------

/// Welcher spektrale Kanal aus [`SpektrumRechner`] abgefragt wird.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpektrumSpur {
    Mid,
    Side,
    Links,
    Rechts,
    Stereo,
}

#[derive(Clone)]
struct SpurPuffer {
    /// geglätteter Pegel je Bin in dB (ohne Neigung)
    db: Vec<f32>,
    /// Peak-Hold-Pegel je Bin in dB (ohne Neigung)
    peak_db: Vec<f32>,
    /// lineare Leistung passend zu `db` (spart 80.000 `powf`-Aufrufe je Frame in `praefixe_bauen`)
    lin: Vec<f64>,
    /// lineare Leistung passend zu `peak_db`
    peak_lin: Vec<f64>,
    /// Präfixsumme linearer Leistung für O(1)-Oktavglättung (`len = bins + 1`)
    prefix: Vec<f64>,
    /// Präfixsumme linearer Leistung für geglätteten Peak-Hold (`len = bins + 1`)
    prefix_peak: Vec<f64>,
}

impl SpurPuffer {
    fn neu(bins: usize) -> Self {
        SpurPuffer {
            db: vec![SPEKTRUM_BODEN_DB; bins],
            peak_db: vec![SPEKTRUM_BODEN_DB; bins],
            lin: vec![0.0; bins],
            peak_lin: vec![0.0; bins],
            prefix: vec![0.0; bins + 1],
            prefix_peak: vec![0.0; bins + 1],
        }
    }

    fn peak_leeren(&mut self) {
        self.peak_db.fill(SPEKTRUM_BODEN_DB);
        self.peak_lin.fill(0.0);
        self.prefix_peak.fill(0.0);
    }

    fn praefixe_bauen(&mut self) {
        let mut s = 0.0f64;
        let mut sp = 0.0f64;
        self.prefix[0] = 0.0;
        self.prefix_peak[0] = 0.0;
        for (i, (&p, &pp)) in self.lin.iter().zip(&self.peak_lin).enumerate() {
            s += p;
            sp += pp;
            self.prefix[i + 1] = s;
            self.prefix_peak[i + 1] = sp;
        }
    }

    fn lebendig(&self) -> bool {
        self.db.iter().any(|&d| d > SPEKTRUM_BODEN_DB + 0.2)
    }
}

/// UI-seitiger Stereo-/Mid-Side-FFT-Analyzer (läuft niemals im Audio-Thread!).
///
/// Rechnet `L`, `R`, `Mid`, `Side` und `Stereo` mit einer **einzigen** komplexen FFT
/// (`z = L·w + i·R·w`), unterstützt FFT-Größen `2048..=16384`, konfigurierbare Neigung
/// (`0 / 3 / 4,5 dB/Okt` um 1 kHz), O(1)-Oktavglättung (`Keine / 1/12 / 1/6 / 1/3 Okt`),
/// Abfallgeschwindigkeit, Hold & Peak-Hold sowie direkte Spektrogramm-Spalten.
pub struct SpektrumRechner {
    groesse: usize,
    fft: Arc<dyn Fft<f32>>,
    fenster: Vec<f32>,
    norm: f32,
    zeit_l: Vec<f32>,
    zeit_r: Vec<f32>,
    arbeit: Vec<Complex32>,
    mid: SpurPuffer,
    side: SpurPuffer,
    links: SpurPuffer,
    rechts: SpurPuffer,
    stereo: SpurPuffer,
    stand: u64,
    abtastrate: f32,
}

impl SpektrumRechner {
    pub fn neu(groesse: usize) -> Self {
        let n = groesse.next_power_of_two().clamp(1024, 16_384);
        let fenster: Vec<f32> = (0..n)
            .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos())
            .collect();
        let norm = 2.0 / fenster.iter().sum::<f32>();
        let bins = n / 2 + 1;
        SpektrumRechner {
            groesse: n,
            fft: FftPlanner::new().plan_fft_forward(n),
            fenster,
            norm,
            zeit_l: vec![0.0; n],
            zeit_r: vec![0.0; n],
            arbeit: vec![Complex32::default(); n],
            mid: SpurPuffer::neu(bins),
            side: SpurPuffer::neu(bins),
            links: SpurPuffer::neu(bins),
            rechts: SpurPuffer::neu(bins),
            stereo: SpurPuffer::neu(bins),
            stand: 0,
            abtastrate: 48_000.0,
        }
    }

    pub fn groesse(&self) -> usize {
        self.groesse
    }

    pub fn abtastrate(&self) -> f32 {
        self.abtastrate
    }

    /// FFT-Größe bei Bedarf wechseln (nur wenn verändert).
    pub fn groesse_setzen(&mut self, groesse: usize) {
        let n = groesse.next_power_of_two().clamp(1024, 16_384);
        if n != self.groesse {
            let sr = self.abtastrate;
            *self = SpektrumRechner::neu(n);
            self.abtastrate = sr;
        }
    }

    /// Peak-Hold-Kurven aller Kanäle auf Boden zurücksetzen.
    pub fn peak_zuruecksetzen(&mut self) {
        self.mid.peak_leeren();
        self.side.peak_leeren();
        self.links.peak_leeren();
        self.rechts.peak_leeren();
        self.stereo.peak_leeren();
    }

    /// Prüft, ob noch irgendeine Spektrum-Kurve oberhalb des Bodens liegt (für 0-Hz-Idle).
    pub fn ist_ueber_boden(&self) -> bool {
        self.mid.lebendig() || self.side.lebendig() || self.stereo.lebendig()
    }

    /// Spektrum aus `abgriff` aktualisieren.
    /// Liefert `true`, wenn neue Samples verarbeitet wurden oder Kurven noch sichtbar abfallen.
    #[allow(clippy::too_many_arguments)]
    pub fn aktualisieren(
        &mut self,
        abgriff: &StereoAbgriff,
        sr: f32,
        dt: f32,
        fft_groesse: usize,
        abfall_db_s: f32,
        hold: bool,
        signal_aktiv: bool,
    ) -> bool {
        self.groesse_setzen(fft_groesse);
        self.abtastrate = sr.max(1000.0);
        if hold {
            return false;
        }

        let stand = abgriff.stand();
        let neu = stand != self.stand && signal_aktiv;
        if stand != self.stand {
            self.stand = stand;
        }

        let abfall = if abfall_db_s <= 0.0 { 0.0 } else { abfall_db_s * dt.clamp(0.0, 0.25) };

        if !neu {
            if abfall <= 0.0 {
                return false;
            }
            let abfall_mul = (-(abfall as f64) * (std::f64::consts::LN_10 / 10.0)).exp();
            let mut bewegt = false;
            for spur in [&mut self.mid, &mut self.side, &mut self.links, &mut self.rechts, &mut self.stereo] {
                let mut aend = false;
                for (d, l) in spur.db.iter_mut().zip(&mut spur.lin) {
                    if *d > SPEKTRUM_BODEN_DB {
                        let nd = (*d - abfall).max(SPEKTRUM_BODEN_DB);
                        *d = nd;
                        *l = if nd > SPEKTRUM_BODEN_DB + 0.05 { *l * abfall_mul } else { 0.0 };
                        aend = true;
                    }
                }
                if aend {
                    spur.praefixe_bauen();
                    bewegt = true;
                }
            }
            return bewegt;
        }

        abgriff.lesen(&mut self.zeit_l, &mut self.zeit_r);
        self.fft_rechnen(abfall);
        true
    }

    /// Direkte Berechnung aus einem Stereo-Buffer (für deterministische Tests & Snapshots).
    pub fn verarbeiten_puffer(&mut self, l: &[f32], r: &[f32], sr: f32, abfall_db: f32) {
        self.abtastrate = sr.max(1000.0);
        let n = self.groesse;
        let len = l.len().min(r.len());
        let kop = len.min(n);
        let leer = n - kop;
        self.zeit_l[..leer].fill(0.0);
        self.zeit_r[..leer].fill(0.0);
        self.zeit_l[leer..].copy_from_slice(&l[len - kop..]);
        self.zeit_r[leer..].copy_from_slice(&r[len - kop..]);
        self.fft_rechnen(abfall_db.max(0.0));
    }

    fn fft_rechnen(&mut self, abfall: f32) {
        let n = self.groesse;
        for i in 0..n {
            let w = self.fenster[i];
            self.arbeit[i] = Complex32::new(self.zeit_l[i] * w, self.zeit_r[i] * w);
        }
        self.fft.process(&mut self.arbeit);

        let bins = n / 2 + 1;
        let norm2 = (self.norm as f64) * (self.norm as f64);
        let abfall_mul = if abfall <= 0.0 { 1.0 } else { (-(abfall as f64) * (std::f64::consts::LN_10 / 10.0)).exp() };
        let boden_lin = 1.0e-12f64;

        for k in 0..bins {
            let zk = self.arbeit[k];
            let zm = self.arbeit[if k == 0 { 0 } else { n - k }].conj();
            // Exakte Zerlegung zweier reeller Signale aus einer komplexen FFT:
            // L[k] = 0.5 * (Z[k] + Z[N-k]*), R[k] = -0.5i * (Z[k] - Z[N-k]*)
            let cl_re = 0.5 * (zk.re + zm.re);
            let cl_im = 0.5 * (zk.im + zm.im);
            let cr_re = 0.5 * (zk.im - zm.im);
            let cr_im = -0.5 * (zk.re - zm.re);
            let cm_re = 0.5 * (cl_re + cr_re);
            let cm_im = 0.5 * (cl_im + cr_im);
            let cs_re = 0.5 * (cl_re - cr_re);
            let cs_im = 0.5 * (cl_im - cr_im);

            let p_l = ((cl_re * cl_re + cl_im * cl_im) as f64) * norm2;
            let p_r = ((cr_re * cr_re + cr_im * cr_im) as f64) * norm2;
            let p_m = ((cm_re * cm_re + cm_im * cm_im) as f64) * norm2;
            let p_s = ((cs_re * cs_re + cs_im * cs_im) as f64) * norm2;
            let p_st = 0.5 * (p_l + p_r);

            let werte = [
                (p_m, &mut self.mid),
                (p_s, &mut self.side),
                (p_l, &mut self.links),
                (p_r, &mut self.rechts),
                (p_st, &mut self.stereo),
            ];
            for (p_jetzt, spur) in werte {
                let (jetzt_db, jetzt_lin) = if p_jetzt > boden_lin {
                    ((10.0 * p_jetzt.log10()) as f32, p_jetzt)
                } else {
                    (SPEKTRUM_BODEN_DB, 0.0)
                };
                let alt_db = spur.db[k];
                let abgefallen_db = if abfall <= 0.0 { alt_db } else { alt_db - abfall };
                if jetzt_db >= abgefallen_db {
                    spur.db[k] = jetzt_db;
                    spur.lin[k] = if jetzt_db > SPEKTRUM_BODEN_DB + 0.05 { jetzt_lin } else { 0.0 };
                } else {
                    let nd = abgefallen_db.max(SPEKTRUM_BODEN_DB);
                    spur.db[k] = nd;
                    spur.lin[k] = if nd > SPEKTRUM_BODEN_DB + 0.05 { spur.lin[k] * abfall_mul } else { 0.0 };
                }
                if jetzt_db > spur.peak_db[k] {
                    spur.peak_db[k] = jetzt_db;
                    spur.peak_lin[k] = if jetzt_db > SPEKTRUM_BODEN_DB + 0.05 { jetzt_lin } else { 0.0 };
                }
            }
        }

        self.mid.praefixe_bauen();
        self.side.praefixe_bauen();
        self.links.praefixe_bauen();
        self.rechts.praefixe_bauen();
        self.stereo.praefixe_bauen();
    }

    fn spur(&self, s: SpektrumSpur) -> &SpurPuffer {
        match s {
            SpektrumSpur::Mid => &self.mid,
            SpektrumSpur::Side => &self.side,
            SpektrumSpur::Links => &self.links,
            SpektrumSpur::Rechts => &self.rechts,
            SpektrumSpur::Stereo => &self.stereo,
        }
    }

    /// Pegel in dB bei Frequenz `f_hz` mit konfigurierbarer Neigung (`dB/Okt` um 1 kHz) und
    /// O(1)-Oktavglättung (`Keine`, `1/12`, `1/6`, `1/3 Okt`).
    pub fn db_bei(
        &self,
        spur: SpektrumSpur,
        f_hz: f32,
        neigung_db_okt: f32,
        glaettung: SpektrumGlaettung,
        peak_hold: bool,
    ) -> f32 {
        let p = self.spur(spur);
        let bins = p.db.len();
        if bins < 2 {
            return SPEKTRUM_BODEN_DB;
        }
        let f = f_hz.clamp(1.0, self.abtastrate * 0.5);
        let n_f = self.groesse as f32;
        let roh = match glaettung.oktav_bruchteil() {
            None => {
                let x = (f * n_f / self.abtastrate).clamp(0.0, (bins - 1) as f32);
                let i = (x.floor() as usize).min(bins - 2);
                let t = x - i as f32;
                let arr = if peak_hold { &p.peak_db } else { &p.db };
                arr[i] + (arr[i + 1] - arr[i]) * t
            }
            Some(okt) => {
                let halb = 2.0f32.powf(okt * 0.5);
                let b_lo = ((f / halb) * n_f / self.abtastrate).clamp(0.0, (bins - 1) as f32);
                let b_hi = ((f * halb) * n_f / self.abtastrate).clamp(0.0, (bins - 1) as f32);
                if b_hi - b_lo <= 1.0 {
                    // Im tiefen Bass (Bandbreite < 1 Bin) fein zwischen Nachbar-Bins interpolieren
                    let x = (f * n_f / self.abtastrate).clamp(0.0, (bins - 1) as f32);
                    let i = (x.floor() as usize).min(bins - 2);
                    let t = x - i as f32;
                    let arr = if peak_hold { &p.peak_db } else { &p.db };
                    arr[i] + (arr[i + 1] - arr[i]) * t
                } else {
                    let pref = if peak_hold { &p.prefix_peak } else { &p.prefix };
                    let interp = |pos: f32| -> f64 {
                        let s = (pos + 0.5).clamp(0.0, bins as f32);
                        let i = (s.floor() as usize).min(bins);
                        if i == bins {
                            return pref[bins];
                        }
                        let frac = (s - i as f32) as f64;
                        pref[i] + (pref[i + 1] - pref[i]) * frac
                    };
                    let sum = (interp(b_hi) - interp(b_lo)).max(0.0);
                    let mittel = sum / (b_hi - b_lo) as f64;
                    if mittel > 1.0e-12 {
                        (10.0 * mittel.log10()) as f32
                    } else {
                        SPEKTRUM_BODEN_DB
                    }
                }
            }
        };
        if roh <= SPEKTRUM_BODEN_DB + 0.05 {
            SPEKTRUM_BODEN_DB
        } else {
            roh + neigung_db_okt * (f / 1000.0).log2()
        }
    }

    /// Größter Pegel in `von..bis` Hz (verhindert Verschlucken schmaler Spitzen in den Höhen).
    pub fn db_bereich(
        &self,
        spur: SpektrumSpur,
        von: f32,
        bis: f32,
        neigung_db_okt: f32,
        glaettung: SpektrumGlaettung,
        peak_hold: bool,
    ) -> f32 {
        if glaettung != SpektrumGlaettung::Keine {
            return self.db_bei(spur, (von * bis).sqrt(), neigung_db_okt, glaettung, peak_hold);
        }
        let p = self.spur(spur);
        let bins = p.db.len();
        let arr = if peak_hold { &p.peak_db } else { &p.db };
        let a = (von.max(0.0) * self.groesse as f32 / self.abtastrate).floor() as usize;
        let b = (bis.max(0.0) * self.groesse as f32 / self.abtastrate).ceil() as usize;
        if b <= a + 1 {
            return self.db_bei(spur, (von + bis) * 0.5, neigung_db_okt, SpektrumGlaettung::Keine, peak_hold);
        }
        let b = b.min(bins - 1);
        let a = a.min(b);
        let roh = arr[a..=b].iter().copied().fold(SPEKTRUM_BODEN_DB, f32::max);
        if roh <= SPEKTRUM_BODEN_DB + 0.05 {
            SPEKTRUM_BODEN_DB
        } else {
            roh + neigung_db_okt * (((von + bis) * 0.5).max(1.0) / 1000.0).log2()
        }
    }

    /// Dominante Frequenz (20…20 000 Hz) & Anzeigewert in dB für die Ruhe-Anzeige.
    pub fn spitzen_frequenz(&self, spur: SpektrumSpur, neigung_db_okt: f32) -> Option<(f32, f32)> {
        let p = self.spur(spur);
        let bins = p.db.len();
        let b_min = ((20.0 * self.groesse as f32 / self.abtastrate).ceil() as usize).clamp(1, bins - 1);
        let b_max = ((20_000.0 * self.groesse as f32 / self.abtastrate).floor() as usize).clamp(b_min, bins - 1);
        let mut best_k = b_min;
        let mut best_db = SPEKTRUM_BODEN_DB;
        for k in b_min..=b_max {
            let f = k as f32 * self.abtastrate / self.groesse as f32;
            let d = p.db[k];
            if d > SPEKTRUM_BODEN_DB + 1.0 {
                let adj = d + neigung_db_okt * (f / 1000.0).log2();
                if adj > best_db {
                    best_db = adj;
                    best_k = k;
                }
            }
        }
        if best_db <= SPEKTRUM_BODEN_DB + 1.0 {
            return None;
        }
        let f = best_k as f32 * self.abtastrate / self.groesse as f32;
        Some((f, best_db))
    }

    /// Füllt eine logarithmische Spektrogramm-Spalte (`zeilen[0]` = `f_min` unten bis
    /// `zeilen[len-1]` = `f_max` oben) mit dB-Pegeln der gewählten Quelle.
    pub fn spektrogramm_spalte(
        &self,
        quelle: SpektrogrammQuelle,
        f_min: f32,
        f_max: f32,
        neigung_db_okt: f32,
        zeilen: &mut [f32],
    ) {
        let h = zeilen.len();
        if h == 0 {
            return;
        }
        let spur = match quelle {
            SpektrogrammQuelle::Stereo => SpektrumSpur::Stereo,
            SpektrogrammQuelle::Mid => SpektrumSpur::Mid,
            SpektrogrammQuelle::Side => SpektrumSpur::Side,
        };
        let ratio = (f_max / f_min.max(1.0)).max(1.01);
        for (i, out) in zeilen.iter_mut().enumerate() {
            let t0 = (i as f32 - 0.5).max(0.0) / h as f32;
            let t1 = (i as f32 + 0.5).min(h as f32) / h as f32;
            let f0 = f_min * ratio.powf(t0);
            let f1 = f_min * ratio.powf(t1);
            *out = self.db_bereich(spur, f0, f1, neigung_db_okt, SpektrumGlaettung::Keine, false);
        }
    }
}

// ---------------------------------------------------------------------------
// Oszilloskop-Fenster-Extraktion (Tempo-Sync, Nulldurchgangs-Trigger, Freilauf)
// ---------------------------------------------------------------------------

/// Aufbereitetes Oszilloskop-Fenster für die Zeichenstufe.
#[derive(Clone, Debug, Default)]
pub struct OsziFenster {
    /// Linker Kanal (oder Mid bei `MidSide`) — normalisiert auf die Breite
    pub a: Vec<f32>,
    /// Rechter Kanal (oder Side bei `MidSide`)
    pub b: Vec<f32>,
    /// Im Tempo-Sync-Modus: normierte X-Position `0..=1` des Sweep-Kopfes (trennt neuen & alten Zyklus)
    pub sweep_x: Option<f32>,
    /// Anzahl der vertikalen Raster-Unterteilungen (z. B. 4 Schläge bei 1 Takt)
    pub raster_teile: usize,
    /// Fensterlänge in Millisekunden (für Telemetrie)
    pub dauer_ms: f32,
}

/// Berechnet das aktuelle Oszilloskop-Fenster (Tempo-Sync mit stabiler Beat-Ausrichtung,
/// steigender Nulldurchgangs-Trigger mit Hysterese oder Freilauf).
#[allow(clippy::too_many_arguments)]
pub fn oszi_fenster_berechnen(
    abgriff: &StereoAbgriff,
    sr: f64,
    bpm: f64,
    ende_schlag: f64,
    modus: OszilloskopModus,
    teilung: OszilloskopTeilung,
    mid_side: bool,
    punkte: usize,
) -> OsziFenster {
    let sr = sr.max(1000.0);
    let bpm = bpm.clamp(20.0, 999.0);
    let punkte = punkte.clamp(32, 2048);

    match modus {
        OszilloskopModus::TempoSync => {
            let schlaege = teilung.schlaege();
            let dauer_s = schlaege * 60.0 / bpm;
            let win = ((dauer_s * sr).round() as usize).clamp(32, STEREO_ABGRIFF_LAENGE - 512);
            let mut rl = vec![0.0f32; win];
            let mut rr = vec![0.0f32; win];
            abgriff.lesen(&mut rl, &mut rr);

            // Beat-synchrone Phase: Schlag 0 liegt fest links, Sweep-Kopf bei `head`.
            let phase = ende_schlag.rem_euclid(schlaege) / schlaege;
            let head = ((phase * win as f64).round() as usize).min(win - 1);

            let mut a = vec![0.0f32; punkte];
            let mut b = vec![0.0f32; punkte];
            for (px, (oa, ob)) in a.iter_mut().zip(&mut b).enumerate() {
                let s0 = px * win / punkte;
                let s1 = ((px + 1) * win / punkte).max(s0 + 1).min(win);
                // Repräsentatives Extremum je Bildspalte (hält Transienten wie Kick-Klick scharf!)
                let mut best_a = 0.0f32;
                let mut best_b = 0.0f32;
                for s in s0..s1 {
                    // Rückabbildung Bildschirm-Position `s` -> Index `i` in `rl`/`rr`:
                    // (head + i + 1) % win == s  ==>  i = (s + win - head - 1) % win
                    let i = (s + win - head - 1) % win;
                    let (va, vb) = if mid_side {
                        (0.5 * (rl[i] + rr[i]), 0.5 * (rl[i] - rr[i]))
                    } else {
                        (rl[i], rr[i])
                    };
                    if va.abs() >= best_a.abs() {
                        best_a = va;
                    }
                    if vb.abs() >= best_b.abs() {
                        best_b = vb;
                    }
                }
                *oa = best_a;
                *ob = best_b;
            }
            let raster_teile = match teilung {
                OszilloskopTeilung::Sechzehntel | OszilloskopTeilung::Achtel | OszilloskopTeilung::Viertel => 4,
                OszilloskopTeilung::Halbe => 2,
                OszilloskopTeilung::Takt1 => 4,
                OszilloskopTeilung::Takt2 => 8,
            };
            OsziFenster {
                a,
                b,
                sweep_x: Some(phase as f32),
                raster_teile,
                dauer_ms: (dauer_s * 1000.0) as f32,
            }
        }
        OszilloskopModus::Trigger => {
            // ~20 ms Fenster (bei 48 kHz = 960 Samples), Suche über 4096 Samples für stabiles Locking
            let win = ((0.020 * sr).round() as usize).clamp(128, 4096);
            let suche = (win * 3).min(STEREO_ABGRIFF_LAENGE - 64);
            let mut rl = vec![0.0f32; suche];
            let mut rr = vec![0.0f32; suche];
            abgriff.lesen(&mut rl, &mut rr);

            // Hysterese-Trigger auf steigendem Nulldurchgang der Mono-Summe
            let max_amp = rl
                .iter()
                .zip(&rr)
                .map(|(x, y)| ((x + y) * 0.5).abs())
                .fold(0.0f32, f32::max);
            let schwelle = (max_amp * 0.12).max(1.0e-4);
            let max_start = suche.saturating_sub(win + 2);
            let mut trig_pos: f32 = max_start as f32;
            let mut negativ_gesehen = false;
            // Rückwärts ab dem jüngsten vollständigen Fenster suchen → geringste Latenz & felsenfest
            for i in (1..=max_start).rev() {
                let m1 = 0.5 * (rl[i] + rr[i]);
                let m0 = 0.5 * (rl[i - 1] + rr[i - 1]);
                if m0 <= 0.0 && m1 > 0.0 {
                    // Prüfen, ob davor kurzzeitig negativ unter −schwelle (unterdrückt Rausch-Jitter)
                    let mut tief = 0.0f32;
                    for j in i.saturating_sub(64)..i {
                        tief = tief.min(0.5 * (rl[j] + rr[j]));
                    }
                    if tief <= -schwelle {
                        let frac = if (m1 - m0).abs() > 1.0e-9 { -m0 / (m1 - m0) } else { 0.0 };
                        trig_pos = (i - 1) as f32 + frac.clamp(0.0, 1.0);
                        negativ_gesehen = true;
                        break;
                    }
                }
            }
            if !negativ_gesehen {
                trig_pos = max_start as f32;
            }
            let mut a = vec![0.0f32; punkte];
            let mut b = vec![0.0f32; punkte];
            for px in 0..punkte {
                let pos = trig_pos + (px as f32 / (punkte - 1).max(1) as f32) * (win - 1) as f32;
                let idx = (pos.floor() as usize).min(suche - 2);
                let t = (pos - idx as f32).clamp(0.0, 1.0);
                let vl = rl[idx] + (rl[idx + 1] - rl[idx]) * t;
                let vr = rr[idx] + (rr[idx + 1] - rr[idx]) * t;
                if mid_side {
                    a[px] = 0.5 * (vl + vr);
                    b[px] = 0.5 * (vl - vr);
                } else {
                    a[px] = vl;
                    b[px] = vr;
                }
            }
            OsziFenster {
                a,
                b,
                sweep_x: None,
                raster_teile: 4,
                dauer_ms: (win as f64 / sr * 1000.0) as f32,
            }
        }
        OszilloskopModus::Freilauf => {
            let win = ((0.040 * sr).round() as usize).clamp(256, 4096);
            let mut rl = vec![0.0f32; win];
            let mut rr = vec![0.0f32; win];
            abgriff.lesen(&mut rl, &mut rr);
            let mut a = vec![0.0f32; punkte];
            let mut b = vec![0.0f32; punkte];
            for px in 0..punkte {
                let s0 = px * win / punkte;
                let s1 = ((px + 1) * win / punkte).max(s0 + 1).min(win);
                let mut best_a = 0.0f32;
                let mut best_b = 0.0f32;
                for i in s0..s1 {
                    let (va, vb) = if mid_side {
                        (0.5 * (rl[i] + rr[i]), 0.5 * (rl[i] - rr[i]))
                    } else {
                        (rl[i], rr[i])
                    };
                    if va.abs() >= best_a.abs() {
                        best_a = va;
                    }
                    if vb.abs() >= best_b.abs() {
                        best_b = vb;
                    }
                }
                a[px] = best_a;
                b[px] = best_b;
            }
            OsziFenster {
                a,
                b,
                sweep_x: None,
                raster_teile: 4,
                dauer_ms: (win as f64 / sr * 1000.0) as f32,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    #[test]
    fn stereo_abgriff_schreiben_und_lesen() {
        let a = StereoAbgriff::neu(true);
        let l: Vec<f32> = (0..1000).map(|i| i as f32).collect();
        let r: Vec<f32> = (0..1000).map(|i| -(i as f32)).collect();
        a.schreiben(&l, &r);
        assert_eq!(a.stand(), 1000);
        let (mut zl, mut zr) = ([0.0f32; 4], [0.0f32; 4]);
        a.lesen(&mut zl, &mut zr);
        assert_eq!(zl, [996.0, 997.0, 998.0, 999.0]);
        assert_eq!(zr, [-996.0, -997.0, -998.0, -999.0]);
    }

    #[test]
    fn single_fft_trennt_mid_und_side_exakt() {
        let sr = 48_000.0f32;
        let n = 8192usize;
        // exakt auf Bin 171 (~1001.95 Hz)
        let f = 171.0 * sr / n as f32;
        let ton: Vec<f32> = (0..n)
            .map(|i| 0.5 * (TAU * f as f64 * i as f64 / sr as f64).sin() as f32)
            .collect();
        let neg: Vec<f32> = ton.iter().map(|x| -x).collect();

        // 1. Reines Mono-Signal: Mid bei −6,02 dB, Side am Boden
        let mut sp = SpektrumRechner::neu(n);
        sp.verarbeiten_puffer(&ton, &ton, sr, 0.0);
        let m_db = sp.db_bei(SpektrumSpur::Mid, f, 0.0, SpektrumGlaettung::Keine, false);
        let s_db = sp.db_bei(SpektrumSpur::Side, f, 0.0, SpektrumGlaettung::Keine, false);
        assert!((m_db + 6.02).abs() < 0.05, "Mid: {m_db}");
        assert!(s_db <= -110.0, "Side bei Mono muss am Boden liegen: {s_db}");

        // 2. Gegenphasiges Signal (L = -R): Side bei −6,02 dB, Mid am Boden
        let mut sp2 = SpektrumRechner::neu(n);
        sp2.verarbeiten_puffer(&ton, &neg, sr, 0.0);
        let m2 = sp2.db_bei(SpektrumSpur::Mid, f, 0.0, SpektrumGlaettung::Keine, false);
        let s2 = sp2.db_bei(SpektrumSpur::Side, f, 0.0, SpektrumGlaettung::Keine, false);
        assert!((s2 + 6.02).abs() < 0.05, "Side: {s2}");
        assert!(m2 <= -110.0, "Mid bei Gegenphase muss am Boden liegen: {m2}");
    }
}
