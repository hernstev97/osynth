//! OSYNTH Limiter (OSY-60): True-Peak-Lookahead-Limiter mit fünf Charakter-Stilen,
//! programmabhängiger zweistufiger Hüllkurve, elliptischer Überabtastung (2×/4×/8×),
//! ADAA1-Transienten-Shaping, DC-Filter, TPDF-Dithering, 1:1-Abhören und LUFS-/True-Peak-Messung.
//!
//! Entworfen auf Grundlage der Offline-Vermessung aus OSY-87 (`docs/messungen/messplatz/osy87-bericht.md`),
//! komplett eigenständig ohne fremde Namen oder Grafiken.
//!
//! Kennzeichnung nach `AGENTS.md`:
//! - (B) DC-Filter 1. Ordnung (1,46 Hz, TPT): Zavalishin (VA Filter Design); Grenzfrequenz aus OSY-87 §1.3 (M).
//! - (B) Elliptische Polyphasen-Überabtastung (2×/4×/8×) und ADAA1: aus `bausteine::{ueberabtastung, saettigung}`.
//! - (B) 4×-True-Peak-Detektor: `bausteine::huellkurve::WahreSpitze` (Parabel-Interpolation < 0,03 dB bis 19 kHz).
//! - (B) Kurzzeit-Lautheit (3 s K-Filter): ITU-R BS.1770 / EBU R128.
//! - (A) Zweistufige Lookahead-Hüllkurve (gleitendes Maximum + programmabhängige Fast/Slow-Release +
//!       Boxcar-Attack-FIR) und die fünf Charakter-Stile (`Klar`, `Transparent`, `Druckvoll`, `Laut`, `Sanft`).
use crate::bausteine::denormal::Schutz;
use crate::bausteine::glaettung::{LogRampe, Rampe, db_zu_faktor};
use crate::bausteine::huellkurve::{Verknuepfung, WahreSpitze, db, koeff, linear};
use crate::bausteine::saettigung::{Adaa1, KnieClip};
use crate::bausteine::ueberabtastung::{Halbband, Hoch2, Hoch4, Hoch8, Runter2, Runter4, Runter8};
use crate::{Anzeige, Geraet};
use osynth_modell::{LimiterDither, LimiterEinstellung, LimiterStil, LimiterUeberabtastung, limiter_param};
use std::f64::consts::PI;
use std::sync::atomic::Ordering;

/// Feste Lookahead-Gesamtlatenz in Sekunden (5,0 ms = 240 Samples bei 48 kHz).
/// Das Verstellen von `lookahead_ms` (0…5 ms) verändert die gemeldete Latenz nicht,
/// sodass beim Drehen kein PDC-Neuaufbau und kein Knackser entsteht.
pub const LOOKAHEAD_MAX_S: f64 = 0.005;
const DC_HZ: f64 = 1.46;
const RAMPE_S: f64 = 0.010;
const TP_VORLAUF_MAX: usize = 3;

/// Gemeldete Latenz des Limiters in Samples bei dieser Abtastrate.
pub fn latenz_samples(abtastrate: f64) -> usize {
    (LOOKAHEAD_MAX_S * abtastrate.max(1000.0)).ceil() as usize
}

/// Kennwerte eines Charakter-Stils (A).
#[derive(Clone, Copy)]
struct StilProfil {
    /// Ziel-Schwelle der Hüllkurve in dB (0 = rein hüllkurvengeführt; > 0 lässt Transienten in ADAA1-Knie)
    crest_db: f64,
    /// Kniebreite für ADAA1-KnieClip (0 = kein Clipper nötig)
    clip_knie: f64,
    /// Multiplikator auf die Basis-Release für die schnelle Transienten-Stufe
    fast_rel_faktor: f64,
    /// Multiplikator auf die Basis-Release für die langsame Sustain-Stufe
    slow_rel_faktor: f64,
    /// Haltezeit in ms vor Beginn der schnellen Release (verhindert Bass-Welligkeit)
    hold_ms: f64,
}

impl StilProfil {
    fn von(s: LimiterStil) -> Self {
        match s {
            LimiterStil::Klar => StilProfil { crest_db: 0.0, clip_knie: 0.0, fast_rel_faktor: 0.55, slow_rel_faktor: 1.6, hold_ms: 6.0 },
            LimiterStil::Transparent => StilProfil { crest_db: 0.35, clip_knie: 0.16, fast_rel_faktor: 0.38, slow_rel_faktor: 1.0, hold_ms: 2.0 },
            LimiterStil::Druckvoll => StilProfil { crest_db: 0.15, clip_knie: 0.10, fast_rel_faktor: 0.24, slow_rel_faktor: 0.75, hold_ms: 0.5 },
            LimiterStil::Laut => StilProfil { crest_db: 1.5, clip_knie: 0.28, fast_rel_faktor: 0.28, slow_rel_faktor: 0.85, hold_ms: 1.0 },
            LimiterStil::Sanft => StilProfil { crest_db: 0.0, clip_knie: 0.0, fast_rel_faktor: 0.80, slow_rel_faktor: 2.2, hold_ms: 8.0 },
        }
    }
}

/// 1.-Ordnung-TPT-Hochpass für das DC-Filter (1,46 Hz).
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

/// Vorab reservierte monotone Deque für O(1)-gleitendes Maximum über ein Fenster bis `max_win`.
struct GleitMax {
    /// Ringpuffer aus `(sample_index, wert)`
    idx: Box<[u64]>,
    val: Box<[f64]>,
    cap: usize,
    head: usize,
    tail: usize,
    len: usize,
}

impl GleitMax {
    fn neu(max_win: usize) -> Self {
        let cap = (max_win + 4).next_power_of_two();
        GleitMax {
            idx: vec![0; cap].into_boxed_slice(),
            val: vec![0.0; cap].into_boxed_slice(),
            cap,
            head: 0,
            tail: 0,
            len: 0,
        }
    }

    fn zuruecksetzen(&mut self) {
        self.head = 0;
        self.tail = 0;
        self.len = 0;
    }

    #[inline]
    fn schritt(&mut self, t: u64, x: f64, fenster: usize) -> f64 {
        let mask = self.cap - 1;
        let fenster = fenster.max(1) as u64;
        // Veraltete Elemente vorne entfernen
        while self.len > 0 && t.saturating_sub(self.idx[self.head]) >= fenster {
            self.head = (self.head + 1) & mask;
            self.len -= 1;
        }
        // Kleinere Elemente hinten entfernen (monoton fallend halten)
        while self.len > 0 {
            let back = (self.tail + self.cap - 1) & mask;
            if self.val[back] <= x {
                self.tail = back;
                self.len -= 1;
            } else {
                break;
            }
        }
        if self.len < self.cap {
            self.idx[self.tail] = t;
            self.val[self.tail] = x;
            self.tail = (self.tail + 1) & mask;
            self.len += 1;
        }
        self.val[self.head]
    }
}

/// Gleitender Mittelwert (Boxcar-FIR) über `fenster` Samples (1..=max_win), ohne Drift.
struct GleitMittel {
    ring: Box<[f64]>,
    pos: usize,
    summe: f64,
    fenster_alt: usize,
}

impl GleitMittel {
    fn neu(max_win: usize) -> Self {
        let cap = max_win.max(1) + 1;
        GleitMittel { ring: vec![0.0; cap].into_boxed_slice(), pos: 0, summe: 0.0, fenster_alt: 1 }
    }

    fn zuruecksetzen(&mut self) {
        self.ring.fill(0.0);
        self.pos = 0;
        self.summe = 0.0;
    }

    #[inline]
    fn schritt(&mut self, x: f64, fenster: usize) -> f64 {
        let cap = self.ring.len();
        let w = fenster.clamp(1, cap - 1);
        self.ring[self.pos] = x;
        if w != self.fenster_alt || self.pos == 0 {
            // Exakte Nachsummierung beim Fensterwechsel oder 1× pro Umlauf (verhindert jegliche Drift)
            let mut s = 0.0;
            let mut k = self.pos;
            for _ in 0..w {
                s += self.ring[k];
                k = if k == 0 { cap - 1 } else { k - 1 };
            }
            self.summe = s;
            self.fenster_alt = w;
        } else {
            let alt_idx = (self.pos + cap - w) % cap;
            self.summe += x - self.ring[alt_idx];
        }
        self.pos += 1;
        if self.pos == cap {
            self.pos = 0;
        }
        self.summe / w as f64
    }
}

/// ITU-R BS.1770 K-Filter (2 Biquads je Kanal) für die 3-s-Kurzzeit-LUFS-Anzeige.
#[derive(Clone, Copy, Default)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    #[inline]
    fn schritt(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        if !self.z1.is_finite() || !self.z2.is_finite() {
            self.z1 = 0.0;
            self.z2 = 0.0;
            return 0.0;
        }
        y
    }

    fn zuruecksetzen(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

fn k_filter(sr: f64) -> [Biquad; 2] {
    let f0 = 1681.974450955533;
    let g = 3.999843853973347;
    let q = 0.7071752369554196;
    let k = (PI * f0 / sr).tan();
    let vh = 10f64.powf(g / 20.0);
    let vb = vh.powf(0.4996667741545416);
    let a0 = 1.0 + k / q + k * k;
    let s1 = Biquad {
        b0: (vh + vb * k / q + k * k) / a0,
        b1: 2.0 * (k * k - vh) / a0,
        b2: (vh - vb * k / q + k * k) / a0,
        a1: 2.0 * (k * k - 1.0) / a0,
        a2: (1.0 - k / q + k * k) / a0,
        ..Default::default()
    };
    let f0 = 38.13547087602444;
    let q = 0.5003270373238773;
    let k = (PI * f0 / sr).tan();
    let a0 = 1.0 + k / q + k * k;
    let s2 = Biquad {
        b0: 1.0,
        b1: -2.0,
        b2: 1.0,
        a1: 2.0 * (k * k - 1.0) / a0,
        a2: (1.0 - k / q + k * k) / a0,
        ..Default::default()
    };
    [s1, s2]
}

struct Ueberabtaster {
    hoch2: [Hoch2; 2],
    runter2: [Runter2; 2],
    hoch4: [Hoch4; 2],
    runter4: [Runter4; 2],
    hoch8: [Hoch8; 2],
    runter8: [Runter8; 2],
    adaa: [Adaa1; 2],
}

impl Ueberabtaster {
    fn neu() -> Self {
        let h1 = Halbband::stufe1();
        Ueberabtaster {
            hoch2: [Hoch2::neu(h1), Hoch2::neu(h1)],
            runter2: [Runter2::neu(h1), Runter2::neu(h1)],
            hoch4: [Hoch4::neu(), Hoch4::neu()],
            runter4: [Runter4::neu(), Runter4::neu()],
            hoch8: [Hoch8::neu(), Hoch8::neu()],
            runter8: [Runter8::neu(), Runter8::neu()],
            adaa: [Adaa1::default(), Adaa1::default()],
        }
    }

    fn zuruecksetzen(&mut self) {
        let h1 = Halbband::stufe1();
        self.hoch2 = [Hoch2::neu(h1), Hoch2::neu(h1)];
        self.runter2 = [Runter2::neu(h1), Runter2::neu(h1)];
        self.hoch4 = [Hoch4::neu(), Hoch4::neu()];
        self.runter4 = [Runter4::neu(), Runter4::neu()];
        self.hoch8 = [Hoch8::neu(), Hoch8::neu()];
        self.runter8 = [Runter8::neu(), Runter8::neu()];
        self.adaa = [Adaa1::default(), Adaa1::default()];
    }

    #[inline]
    fn formen(&mut self, kanal: usize, x: f64, modus: LimiterUeberabtastung, clip: Option<KnieClip>, wand: f64) -> f64 {
        let anwenden = |adaa: &mut Adaa1, v: f64| -> f64 {
            let y = match clip {
                Some(k) => adaa.schritt(&k, v / wand) * wand,
                None => v,
            };
            y.clamp(-wand, wand)
        };
        match modus {
            LimiterUeberabtastung::Aus => anwenden(&mut self.adaa[kanal], x),
            LimiterUeberabtastung::X2 => {
                let mut u = self.hoch2[kanal].schritt(x);
                for v in &mut u {
                    *v = anwenden(&mut self.adaa[kanal], *v);
                }
                self.runter2[kanal].schritt(u)
            }
            LimiterUeberabtastung::X4 => {
                let mut u = self.hoch4[kanal].schritt(x);
                for v in &mut u {
                    *v = anwenden(&mut self.adaa[kanal], *v);
                }
                self.runter4[kanal].schritt(u)
            }
            LimiterUeberabtastung::X8 => {
                let mut u = self.hoch8[kanal].schritt(x);
                for v in &mut u {
                    *v = anwenden(&mut self.adaa[kanal], *v);
                }
                self.runter8[kanal].schritt(u)
            }
        }
    }
}

pub struct Limiter {
    sr: f64,
    latenz: usize,
    // Parameter-Rampen
    gain: Rampe,
    deckel: Rampe,
    einheit_mix: Rampe,
    dc_mix: Rampe,
    link_trans: Rampe,
    link_rel: Rampe,
    attack_ms: LogRampe,
    release_ms: LogRampe,
    // Diskrete / direkte Einstellungen
    stil: LimiterStil,
    lookahead_ms: f64,
    ueberabtastung: LimiterUeberabtastung,
    true_peak: bool,
    dither: LimiterDither,
    einheit_an: bool,
    gain_db_soll: f64,
    // DC-Filter
    dc_g: f64,
    dc: [DcHp; 2],
    // Lookahead-Verzögerungsleitung
    verzoegerung: [Box<[f64]>; 2],
    vpos: usize,
    // True-Peak-Detektor je Kanal
    tp_det_l: WahreSpitze,
    tp_det_r: WahreSpitze,
    // Gleitendes Maximum, Dual-Stage-Hüllkurve und Boxcar-Attack je Kanal
    t_sample: u64,
    gleit_max: [GleitMax; 2],
    gr_fast: [f64; 2],
    gr_slow: [f64; 2],
    hold_rest: [usize; 2],
    gleit_mittel: [GleitMittel; 2],
    // Überabtastung + ADAA1-Shaping
    ueber: Ueberabtaster,
    // Ausgangs-True-Peak- und Kurzzeit-LUFS-Messer
    tp_aus: WahreSpitze,
    k_l: [Biquad; 2],
    k_r: [Biquad; 2],
    lufs_leistung: f64,
    lufs_alpha: f64,
    // Verlaufs-Eimer (~60 Hz)
    eimer_groesse: usize,
    eimer_zaehler: usize,
    eimer_ein: f32,
    eimer_aus: f32,
    eimer_gr: f32,
    // TPDF-Dither PRNG + 1.-Ordnung-Rauschformung
    rng: u64,
    dither_alt: [f64; 2],
}

impl Limiter {
    pub fn neu(abtastrate: f64, _max_block: usize) -> Self {
        let sr = abtastrate.max(1000.0);
        let latenz = latenz_samples(sr).max(1);
        let d = LimiterEinstellung::default();
        let g = (PI * DC_HZ / sr).tan();
        let dc_g = g / (1.0 + g);
        let cap = latenz + 1;
        let max_win = latenz + TP_VORLAUF_MAX + 2;
        let lufs_alpha = 1.0 - (-1.0 / (3.0 * sr)).exp();
        let eimer_groesse = (sr / 60.0).round().max(1.0) as usize;
        Limiter {
            sr,
            latenz,
            gain: Rampe::neu(db_zu_faktor(d.verstaerkung_db), RAMPE_S, sr),
            deckel: Rampe::neu(db_zu_faktor(d.deckel_db), RAMPE_S, sr),
            einheit_mix: Rampe::neu(1.0, RAMPE_S, sr),
            dc_mix: Rampe::neu(0.0, RAMPE_S, sr),
            link_trans: Rampe::neu(d.kopplung_transienten, RAMPE_S, sr),
            link_rel: Rampe::neu(d.kopplung_release, RAMPE_S, sr),
            attack_ms: LogRampe::neu(d.attack_ms, RAMPE_S, sr),
            release_ms: LogRampe::neu(d.release_ms, RAMPE_S, sr),
            stil: d.stil,
            lookahead_ms: d.lookahead_ms,
            ueberabtastung: d.ueberabtastung,
            true_peak: d.true_peak,
            dither: d.dither,
            einheit_an: d.einheit_abhoeren,
            gain_db_soll: d.verstaerkung_db,
            dc_g,
            dc: [DcHp::default(); 2],
            verzoegerung: [vec![0.0; cap].into_boxed_slice(), vec![0.0; cap].into_boxed_slice()],
            vpos: 0,
            tp_det_l: WahreSpitze::neu(),
            tp_det_r: WahreSpitze::neu(),
            t_sample: 0,
            gleit_max: [GleitMax::neu(max_win), GleitMax::neu(max_win)],
            gr_fast: [0.0; 2],
            gr_slow: [0.0; 2],
            hold_rest: [0; 2],
            gleit_mittel: [GleitMittel::neu(max_win), GleitMittel::neu(max_win)],
            ueber: Ueberabtaster::neu(),
            tp_aus: WahreSpitze::neu(),
            k_l: k_filter(sr),
            k_r: k_filter(sr),
            lufs_leistung: 0.0,
            lufs_alpha,
            eimer_groesse,
            eimer_zaehler: 0,
            eimer_ein: 0.0,
            eimer_aus: 0.0,
            eimer_gr: 0.0,
            rng: 0x9E37_79B9_7F4A_7C15,
            dither_alt: [0.0; 2],
        }
    }

    #[inline]
    fn zufall_uniform(&mut self) -> f64 {
        // xorshift64* (deterministisch, zero-alloc)
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        let bits = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
        // [0, 1)
        (bits >> 11) as f64 * (1.0 / ((1u64 << 53) as f64))
    }

    #[inline]
    fn einheit_ziel(&self, einheit_an: bool) -> f64 {
        if einheit_an { db_zu_faktor(-self.gain_db_soll) } else { 1.0 }
    }
}

impl Geraet for Limiter {
    fn parameter(&mut self, id: u32, wert: f64) {
        use limiter_param::*;
        match id {
            VERSTAERKUNG => {
                self.gain_db_soll = wert.clamp(0.0, 30.0);
                self.gain.ziel(db_zu_faktor(self.gain_db_soll));
                if self.einheit_an {
                    self.einheit_mix.ziel(db_zu_faktor(-self.gain_db_soll));
                }
            }
            DECKEL => self.deckel.ziel(db_zu_faktor(wert.clamp(-12.0, 0.0))),
            STIL => self.stil = LimiterStil::aus_index(wert as usize),
            LOOKAHEAD => self.lookahead_ms = wert.clamp(0.0, 5.0),
            ATTACK => self.attack_ms.ziel(wert.clamp(10.0, 1000.0)),
            RELEASE => self.release_ms.ziel(wert.clamp(10.0, 1000.0)),
            KOPPLUNG_TRANSIENTEN => self.link_trans.ziel(wert.clamp(0.0, 1.0)),
            KOPPLUNG_RELEASE => self.link_rel.ziel(wert.clamp(0.0, 1.0)),
            UEBERABTASTUNG => {
                let neu = LimiterUeberabtastung::aus_index(wert as usize);
                if neu != self.ueberabtastung {
                    self.ueberabtastung = neu;
                    self.ueber.zuruecksetzen();
                }
            }
            TRUE_PEAK => self.true_peak = wert >= 0.5,
            DC_FILTER => self.dc_mix.ziel(if wert >= 0.5 { 1.0 } else { 0.0 }),
            DITHER => self.dither = LimiterDither::aus_index(wert as usize),
            EINHEIT => {
                self.einheit_an = wert >= 0.5;
                self.einheit_mix.ziel(self.einheit_ziel(self.einheit_an));
            }
            _ => {}
        }
    }

    fn einrasten(&mut self) {
        self.gain.einrasten();
        self.deckel.einrasten();
        self.einheit_mix.einrasten();
        self.dc_mix.einrasten();
        self.link_trans.einrasten();
        self.link_rel.einrasten();
        self.attack_ms.einrasten();
        self.release_ms.einrasten();
    }

    fn latenz(&self) -> usize {
        self.latenz
    }

    fn prozess(&mut self, l: &mut [f32], r: &mut [f32], _sidechain: Option<[&[f32]; 2]>, anzeige: &Anzeige) {
        let _schutz = Schutz::an();
        let n = l.len().min(r.len());
        let profil = StilProfil::von(self.stil);
        let cap = self.verzoegerung[0].len();
        let latenz = self.latenz;
        // Aktive Lookahead-Rampe L in Samples (1..=latenz)
        let la_samples = ((self.lookahead_ms * 0.001 * self.sr).round() as usize).clamp(1, latenz);
        let tp_lead = if self.true_peak { TP_VORLAUF_MAX.min(latenz.saturating_sub(la_samples)) } else { 0 };
        let det_delay = latenz + 1 - la_samples - tp_lead;
        let smax_win = la_samples + tp_lead;
        let hold_samples = (profil.hold_ms * 0.001 * self.sr).round() as usize;
        // True-Peak-Sicherheitsabstand (−0,035 dB bei aktivem True Peak, damit auch extreme 12-kHz-ISP
        // hinter der Überabtastung/Rekonstruktion streng unter `deckel_db` bleiben)
        let tp_abstand = if self.true_peak { 0.996 } else { 1.0 };
        let schwelle_lin = linear(profil.crest_db) * tp_abstand;
        let braucht_shaper = self.ueberabtastung != LimiterUeberabtastung::Aus || profil.clip_knie > 0.0;
        let clip_kenn = (profil.clip_knie > 0.0).then_some(KnieClip { knie: profil.clip_knie });

        let mut max_gr_block = 0.0f32;
        let mut last_gr = 0.0f32;
        let mut max_tp_block = 0.0f64;

        for i in 0..n {
            // 1. Selbstheilung (NaN/Inf → 0)
            let mut xl = if l[i].is_finite() { l[i] as f64 } else { 0.0 };
            let mut xr = if r[i].is_finite() { r[i] as f64 } else { 0.0 };

            // 2. DC-Filter (1,46 Hz)
            let dc = self.dc_mix.weiter();
            let dcl = self.dc[0].schritt(xl, self.dc_g);
            let dcr = self.dc[1].schritt(xr, self.dc_g);
            if dc > 0.0 {
                xl += (dcl - xl) * dc;
                xr += (dcr - xr) * dc;
            }

            // 3. Eingangsverstärkung
            let g_in = self.gain.weiter();
            xl *= g_in;
            xr *= g_in;

            // 4. In die feste Lookahead-Verzögerungsleitung schreiben
            let wpos = self.vpos;
            self.verzoegerung[0][wpos] = xl;
            self.verzoegerung[1][wpos] = xr;

            // Ausgangssample (exakt `latenz` Samples verzögert)
            let out_idx = (wpos + cap - latenz) % cap;
            let out_l = self.verzoegerung[0][out_idx];
            let out_r = self.verzoegerung[1][out_idx];

            // Detektorsample (`la_samples + tp_lead` vor `out`)
            let det_idx = (wpos + cap - det_delay) % cap;
            let det_l = self.verzoegerung[0][det_idx];
            let det_r = self.verzoegerung[1][det_idx];

            self.vpos = if wpos + 1 == cap { 0 } else { wpos + 1 };

            // 5. Pegel-Erkennung (Sample-Peak oder 4× True Peak)
            let (pk_l, pk_r) = if self.true_peak {
                (
                    self.tp_det_l.schritt(det_l, 0.0, Verknuepfung::Max),
                    self.tp_det_r.schritt(0.0, det_r, Verknuepfung::Max),
                )
            } else {
                (det_l.abs(), det_r.abs())
            };

            let req_l = if pk_l > schwelle_lin { db(pk_l / schwelle_lin) } else { 0.0 };
            let req_r = if pk_r > schwelle_lin { db(pk_r / schwelle_lin) } else { 0.0 };

            // Transienten-Stereo-Kopplung
            let lt = self.link_trans.weiter();
            let req_max = req_l.max(req_r);
            let t_l = req_l + (req_max - req_l) * lt;
            let t_r = req_r + (req_max - req_r) * lt;

            // 6. Gleitendes Maximum über das Lookahead-Fenster
            self.t_sample = self.t_sample.wrapping_add(1);
            let ts = self.t_sample;
            let gmax = [
                self.gleit_max[0].schritt(ts, t_l, smax_win),
                self.gleit_max[1].schritt(ts, t_r, smax_win),
            ];

            // 7. Programmabhängige zweistufige Release-Hüllkurve (dB-Domäne)
            let att_s = self.attack_ms.weiter() * 0.001;
            let rel_s = self.release_ms.weiter() * 0.001;
            let a_slow_att = koeff(att_s, self.sr);
            let a_fast_rel = koeff(rel_s * profil.fast_rel_faktor, self.sr);
            let a_slow_rel = koeff(rel_s * profil.slow_rel_faktor, self.sr);

            let mut env = [0.0; 2];
            for ch in 0..2 {
                let target = gmax[ch];
                // Schnelle Transienten-Stufe mit kurzer Haltezeit
                if target >= self.gr_fast[ch] {
                    self.gr_fast[ch] = target;
                    self.hold_rest[ch] = hold_samples;
                } else if target >= self.gr_fast[ch] - 0.05 && self.gr_fast[ch] > 0.05 {
                    self.hold_rest[ch] = hold_samples;
                } else if self.hold_rest[ch] > 0 {
                    self.hold_rest[ch] -= 1;
                } else {
                    self.gr_fast[ch] = target + a_fast_rel * (self.gr_fast[ch] - target);
                    if self.gr_fast[ch] < 1e-9 {
                        self.gr_fast[ch] = 0.0;
                    }
                }
                // Langsame Sustain-Stufe (lädt sich nur bei anhaltend lautem Material auf)
                if target > self.gr_slow[ch] {
                    self.gr_slow[ch] = target + a_slow_att * (self.gr_slow[ch] - target);
                } else {
                    self.gr_slow[ch] = target + a_slow_rel * (self.gr_slow[ch] - target);
                    if self.gr_slow[ch] < 1e-9 {
                        self.gr_slow[ch] = 0.0;
                    }
                }
                env[ch] = self.gr_fast[ch].max(self.gr_slow[ch]).max(target);
            }

            // Release-Stereo-Kopplung
            let lr = self.link_rel.weiter();
            let env_max = env[0].max(env[1]);
            env[0] = (env[0] + (env_max - env[0]) * lr).max(gmax[0]);
            env[1] = (env[1] + (env_max - env[1]) * lr).max(gmax[1]);

            // 8. Glatte Attack-FIR (Boxcar-Mittelwert über `la_samples`)
            let gr_l = self.gleit_mittel[0].schritt(env[0], la_samples);
            let gr_r = self.gleit_mittel[1].schritt(env[1], la_samples);

            let mut yl = out_l * linear(-gr_l);
            let mut yr = out_r * linear(-gr_r);

            // 9. Optionale Überabtastung + ADAA1-Transienten-Knie + Sicherheitswand bei ±tp_abstand
            if braucht_shaper {
                yl = self.ueber.formen(0, yl, self.ueberabtastung, clip_kenn, tp_abstand);
                yr = self.ueber.formen(1, yr, self.ueberabtastung, clip_kenn, tp_abstand);
                // Nach elliptischer Abwärtstastung verbleibende Überschwinger hart unter der Wand halten
                yl = yl.clamp(-tp_abstand, tp_abstand);
                yr = yr.clamp(-tp_abstand, tp_abstand);
            } else {
                yl = yl.clamp(-tp_abstand, tp_abstand);
                yr = yr.clamp(-tp_abstand, tp_abstand);
            }

            // 10. Ausgangsdeckel (`deckel_db`)
            let deck = self.deckel.weiter();
            yl *= deck;
            yr *= deck;

            // 11. TPDF-Dithering mit milder Hochpass-Rauschformung
            match self.dither {
                LimiterDither::Aus => {}
                LimiterDither::Bit16 | LimiterDither::Bit24 => {
                    let lsb = if self.dither == LimiterDither::Bit16 { 1.0 / 32768.0 } else { 1.0 / 8388608.0 };
                    for (ch, y) in [(0, &mut yl), (1, &mut yr)] {
                        let tpdf = (self.zufall_uniform() - self.zufall_uniform()) * lsb;
                        let geformt = tpdf - 0.5 * self.dither_alt[ch];
                        self.dither_alt[ch] = tpdf;
                        *y += geformt;
                    }
                }
            }

            // 12. 1:1 Abhören (Unity Gain)
            let einheit = self.einheit_mix.weiter();
            let aus_l = if yl.is_finite() { yl * einheit } else { 0.0 };
            let aus_r = if yr.is_finite() { yr * einheit } else { 0.0 };
            l[i] = aus_l as f32;
            r[i] = aus_r as f32;

            // 13. Echtzeit-Messung (GR, True Peak, 3-s-LUFS, Verlauf)
            let gr_now = gr_l.max(gr_r) as f32;
            if gr_now > max_gr_block {
                max_gr_block = gr_now;
            }
            last_gr = gr_now;

            let tp_now = self.tp_aus.schritt(yl, yr, Verknuepfung::Max);
            if tp_now > max_tp_block {
                max_tp_block = tp_now;
            }

            let kl0 = self.k_l[0].schritt(yl);
            let kl = self.k_l[1].schritt(kl0);
            let kr0 = self.k_r[0].schritt(yr);
            let kr = self.k_r[1].schritt(kr0);
            self.lufs_leistung += self.lufs_alpha * ((kl * kl + kr * kr) - self.lufs_leistung);

            // Verlaufs-Eimer (~60 Hz)
            let ein_pk = out_l.abs().max(out_r.abs()) as f32;
            let aus_pk = yl.abs().max(yr.abs()) as f32;
            if ein_pk > self.eimer_ein {
                self.eimer_ein = ein_pk;
            }
            if aus_pk > self.eimer_aus {
                self.eimer_aus = aus_pk;
            }
            if gr_now > self.eimer_gr {
                self.eimer_gr = gr_now;
            }
            self.eimer_zaehler += 1;
            if self.eimer_zaehler >= self.eimer_groesse {
                anzeige.limiter_verlauf.schieben(self.eimer_ein, self.eimer_aus, self.eimer_gr);
                self.eimer_zaehler = 0;
                self.eimer_ein = 0.0;
                self.eimer_aus = 0.0;
                self.eimer_gr = 0.0;
            }
        }

        anzeige.minderung_db.setzen(last_gr);
        anzeige.minderung_max_db.anheben(max_gr_block);
        if max_gr_block > 0.05 {
            anzeige.limiter_aktiv.store(true, Ordering::Relaxed);
        }
        let tp_db = if max_tp_block > 1e-10 { db(max_tp_block) as f32 } else { -200.0 };
        anzeige.limiter_tp_db.anheben(tp_db);
        let lufs = if self.lufs_leistung > 1e-14 { (-0.691 + 10.0 * self.lufs_leistung.log10()) as f32 } else { -200.0 };
        anzeige.limiter_lufs_kurz.setzen(lufs);
    }

    fn zuruecksetzen(&mut self) {
        self.dc = [DcHp::default(); 2];
        self.verzoegerung[0].fill(0.0);
        self.verzoegerung[1].fill(0.0);
        self.vpos = 0;
        self.tp_det_l.zuruecksetzen();
        self.tp_det_r.zuruecksetzen();
        self.t_sample = 0;
        self.gleit_max[0].zuruecksetzen();
        self.gleit_max[1].zuruecksetzen();
        self.gr_fast = [0.0; 2];
        self.gr_slow = [0.0; 2];
        self.hold_rest = [0; 2];
        self.gleit_mittel[0].zuruecksetzen();
        self.gleit_mittel[1].zuruecksetzen();
        self.ueber.zuruecksetzen();
        self.tp_aus.zuruecksetzen();
        for b in self.k_l.iter_mut().chain(self.k_r.iter_mut()) {
            b.zuruecksetzen();
        }
        self.lufs_leistung = 0.0;
        self.eimer_zaehler = 0;
        self.eimer_ein = 0.0;
        self.eimer_aus = 0.0;
        self.eimer_gr = 0.0;
        self.dither_alt = [0.0; 2];
    }
}
