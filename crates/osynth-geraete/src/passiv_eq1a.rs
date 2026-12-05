//! OSYNTH Passiv-EQ 1A (`OSY-232`): Gekoppeltes passives RC/LC-Filter-Netzwerk
//! mit Vicanek-Anti-Cramping bis 20 kHz und Röhren-/Übertrager-Aufholstufe.
//!
//! ## Topologie (0 Samples gemeldete Latenz, Zero-Alloc, Stille exakt `0.0`)
//! 1. **Gekoppelte passive Tiefen-Brücke (RC-Spannungsteiler 2. Ordnung):**
//!    Kein naives Hintereinanderschalten zweier unabhängiger Standard-Biquads! Boost- und
//!    Atten-Kondensator sitzen im gemeinsamen passiven Teiler mit unterschiedlichen
//!    Zeitkonstanten (`k_b = 0,70`, `k_a = 2,75`): Gleichzeitiges `Low Boost` + `Low Atten`
//!    bei 60 Hz erzeugt den klassischen Sub-Bass-Schub (`< 70 Hz`) **und** gleichzeitigen
//!    Tiefmitten-Dip (`~120–280 Hz`).
//! 2. **Passiver Induktor-LC-Höhen-Boost (2. Ordnung, Vicanek-Anti-Cramping):**
//!    `Bandwidth` (`0` = Scharf … `1` = Breit) steuert Güte und Spitzen-Verstärkung gekoppelt
//!    wie im passiven Schwingkreis. Selbst bei `16 kHz` und `44,1 / 48 kHz` Abtastrate bleibt
//!    die Glockenform ohne Nyquist-Cramping erhalten.
//! 3. **Passive RC-Höhen-Absenkung (1. Ordnung, Vicanek-Anti-Cramping):**
//!    `5 / 10 / 20 kHz` bis ca. `−16 dB`.
//! 4. **Authentischer `EQ Ein/Aus`-Schalter:**
//!    Schaltet nur das passive Filter-Netzwerk auf Durchlass (klickfrei über 25 ms geglättet) —
//!    die **Röhren- & Übertrager-Aufholstufe bleibt aktiv** (klassisches Hardware-Bypass-Voicing).
//! 5. **Röhren- & Übertrager-Aufholstufe (`Aus / Warm / Heiß`) + M/S-Matrix + Mix + Ausgang:**
//!    Nutzt die gemeinsame [`RoehrenStufe`] (`H2 + H3 + H5`, Bass-Fluss, Eingangspegel-Einfluss,
//!    seidiger Oberton-Roll-Off). Stille bleibt exakt `0.0`.
use crate::bausteine::analog::{RoehrenParam, RoehrenStufe};
use crate::bausteine::filter::{Analog, Art, Entwerfer, Kaskade, MAX_TEILE, Satz, Teil, Vorgabe};
use crate::bausteine::glaettung::Rampe;
use crate::bausteine::huellkurve::linear;
use crate::{Anzeige, AtomF32, Geraet};
use osynth_modell::passiv_eq1a::{
    PassivEq1aEinstellung, PassivKanalModus, PassivRoehreModus, passiv_eq1a_param,
};
use std::f64::consts::TAU;
use std::sync::atomic::{AtomicBool, Ordering};

/// Glättungszeit für stetige Parameter und Filterwechsel (Sekunden).
const GLEIT_S: f64 = 0.025;
/// Stapel-Blockgröße für Zero-Alloc-Filterverarbeitung.
const CHUNK: usize = 64;

/// Anzeige-Brücke von OSYNTH Passiv-EQ 1A (Audio-Thread schreibt, Oberfläche liest).
pub struct PassivEq1aAnzeige {
    /// Ausgangsspitze seit dem letzten Lesen (linear, für dezente Signal-/Sättigungs-LED)
    pub aus_spitze: AtomF32,
    /// Momentane Röhren-Aussteuerung (0…1)
    pub saettigung: AtomF32,
    /// Signal aktiv (für 0-Hz-Idle in der Oberfläche)
    pub aktiv: AtomicBool,
}

impl PassivEq1aAnzeige {
    pub fn neu() -> Self {
        PassivEq1aAnzeige {
            aus_spitze: AtomF32::neu(0.0),
            saettigung: AtomF32::neu(0.0),
            aktiv: AtomicBool::new(false),
        }
    }
}

/// Berechnet den digitalen Vicanek-Satz der 3 gekoppelten passiven EQ-Sektionen.
/// Bei `eq_ein == false` liefert die Funktion exakt [`Satz::DURCHLASS`].
pub fn passiv_satz(e: &PassivEq1aEinstellung, entwerfer: &Entwerfer) -> Satz {
    let mut satz = Satz { teile: [Teil::DURCHLASS; MAX_TEILE], n: 3 };
    if !e.eq_ein {
        return satz;
    }
    let sr = entwerfer.abtastrate();

    // 1. Gekoppelte passive Tiefen-Brücke (RC-Spannungsteiler 2. Ordnung)
    // H_low(s_n) = ((R_s + R_p)/R_p) * N_shunt(s_n) / (N_shunt(s_n) + N_series(s_n))
    let b = (e.low_boost / 10.0).clamp(0.0, 1.0).powf(1.18);
    let a = (e.low_atten / 10.0).clamp(0.0, 1.0).powf(1.85);
    if b > 1e-6 || a > 1e-6 {
        let r_p = 1.0;
        let r_s = 9.0;
        let r_b = b * 7.6;
        let r_a = a * 65.0;
        let k_b = 0.70;
        let k_a = 2.75;

        let ns0 = r_p + r_b;
        let ns1 = (r_p + r_b) / k_a + r_p / k_b;
        let ns2 = r_p / (k_b * k_a);

        let nt0 = r_s + r_a;
        let nt1 = (r_s + r_a) / k_b + r_s / k_a;
        let nt2 = r_s / (k_b * k_a);

        let d0 = ns0 + nt0;
        let d1 = ns1 + nt1;
        let d2 = ns2 + nt2;
        let scale = (r_s + r_p) / r_p;

        let analog_low = Analog {
            ordnung: 2,
            zaehler: [scale * ns0 / d2, scale * ns1 / d2, scale * ns2 / d2],
            nenner: [d0 / d2, d1 / d2],
            nullen_dc: 0,
            kerbe: false,
            allpass: false,
            bilinear: false,
        };
        let w_low = TAU * e.low_freq.hz() / sr;
        satz.teile[0] = entwerfer.teil(&analog_low, w_low, 0.0);
    }

    // 2. Passiver Induktor-LC-Höhen-Boost (2. Ordnung, gekoppelte Bandbreite & Spitzen-Gain)
    let hb = (e.high_boost / 10.0).clamp(0.0, 1.0).powf(1.20);
    if hb > 1e-6 {
        let bw = e.bandwidth.clamp(0.0, 1.0);
        let k_den = 0.45 + 1.55 * bw;
        let g_peak = hb * (3.15 + 1.55 * bw);
        let analog_hb = Analog {
            ordnung: 2,
            zaehler: [1.0, k_den + g_peak, 1.0],
            nenner: [1.0, k_den],
            nullen_dc: 0,
            kerbe: false,
            allpass: false,
            bilinear: false,
        };
        let w_hb = TAU * e.high_freq.hz() / sr;
        satz.teile[1] = entwerfer.teil(&analog_hb, w_hb, 0.0);
    }

    // 3. Passive RC-Höhen-Absenkung (1. Ordnung, Vicanek-abgeglichen bis 20 kHz)
    let ha = (e.high_atten / 10.0).clamp(0.0, 1.0).powf(1.45);
    if ha > 1e-6 {
        let g_hf = 1.0 / (1.0 + ha * 5.31);
        let analog_ha = Analog {
            ordnung: 1,
            zaehler: [1.0, g_hf, 0.0],
            nenner: [1.0, 0.0],
            nullen_dc: 0,
            kerbe: false,
            allpass: false,
            bilinear: false,
        };
        let w_ha = TAU * e.atten_freq.hz() / sr;
        satz.teile[2] = entwerfer.teil(&analog_ha, w_ha, 0.0);
    }

    satz
}

/// Subtile Übertrager-Flat-Kontur (aktiv bei `Warm` und `Heiß`, auch wenn `eq_ein == false`).
fn uebertrager_satz(roehre: PassivRoehreModus, entwerfer: &Entwerfer) -> Satz {
    let mut satz = Satz { teile: [Teil::DURCHLASS; MAX_TEILE], n: 2 };
    let (low_db, lp_hz) = match roehre {
        PassivRoehreModus::Aus => return satz,
        PassivRoehreModus::Warm => (0.35, 19_500.0),
        PassivRoehreModus::Heiss => (0.55, 17_000.0),
    };
    let sr = entwerfer.abtastrate();
    let s_low = entwerfer.satz(&Vorgabe::neu(Art::TiefenShelf, 85.0, low_db, 0.707, 2));
    if s_low.n > 0 {
        satz.teile[0] = s_low.teile[0];
    }
    if lp_hz < 0.44 * sr {
        let s_lp = entwerfer.satz(&Vorgabe::tiefpass(lp_hz, 1));
        if s_lp.n > 0 {
            satz.teile[1] = s_lp.teile[0];
        }
    }
    satz
}

/// Exakter digitaler Frequenzgang (in dB) des Passiv-EQ 1A bei `hz` Hz.
/// Nützlich für Akustik-Prüfungen und eine optionale Kurven-Vorschau.
pub fn frequenzgang_db(e: &PassivEq1aEinstellung, hz: f64, abtastrate: f64) -> f64 {
    let entwerfer = Entwerfer::neu(abtastrate.max(1000.0));
    let s_eq = passiv_satz(e, &entwerfer);
    let s_tr = uebertrager_satz(e.roehre, &entwerfer);
    let h = s_eq.antwort(hz, abtastrate).mal(s_tr.antwort(hz, abtastrate));
    let m = (1.0 - e.mix) + e.mix * h.betrag();
    20.0 * m.max(1.0e-12).log10() + e.ausgang_db
}

/// Rechnendes Gerät OSYNTH Passiv-EQ 1A.
pub struct PassivEq1a {
    abtastrate: f64,
    /// Voller Vicanek-Entwerfer mit Korrekturabschnitten für null Nyquist-Cramping bis 20 kHz
    entwerfer: Entwerfer,
    e: PassivEq1aEinstellung,
    dirty_eq: bool,
    dirty_tr: bool,

    eq: Kaskade,
    uebertrager: Kaskade,
    roehre: [RoehrenStufe; 2],

    // Klickfreie Parameter-Rampen
    r_mix: Rampe,
    r_aus: Rampe,
    r_h2: Rampe,
    r_h3: Rampe,
    r_h5: Rampe,
    r_pe: Rampe,
    // Sanfte Kanalmodus-Gewichte: [Stereo, Mitte, Seite]
    r_w_stereo: Rampe,
    r_w_mitte: Rampe,
    r_w_seite: Rampe,
}

impl PassivEq1a {
    pub fn neu(abtastrate: f64, _max_block: usize) -> Self {
        let sr = abtastrate.max(1000.0);
        let entwerfer = Entwerfer::neu(sr);
        let e = PassivEq1aEinstellung::default();
        let (h2, h3, h5, pe) = Self::roehren_ziele(e.roehre);
        let (ws, wm, wse) = Self::kanal_gewichte(e.kanal);

        let mut g = PassivEq1a {
            abtastrate: sr,
            entwerfer,
            e: e.clone(),
            dirty_eq: true,
            dirty_tr: true,
            eq: Kaskade::neu(),
            uebertrager: Kaskade::neu(),
            roehre: [RoehrenStufe::neu(sr), RoehrenStufe::neu(sr)],
            r_mix: Rampe::neu(e.mix, GLEIT_S, sr),
            r_aus: Rampe::neu(linear(e.ausgang_db), GLEIT_S, sr),
            r_h2: Rampe::neu(h2, GLEIT_S, sr),
            r_h3: Rampe::neu(h3, GLEIT_S, sr),
            r_h5: Rampe::neu(h5, GLEIT_S, sr),
            r_pe: Rampe::neu(pe, GLEIT_S, sr),
            r_w_stereo: Rampe::neu(ws, GLEIT_S, sr),
            r_w_mitte: Rampe::neu(wm, GLEIT_S, sr),
            r_w_seite: Rampe::neu(wse, GLEIT_S, sr),
        };
        g.eq_aktualisieren(true);
        g.tr_aktualisieren(true);
        g
    }

    fn roehren_ziele(m: PassivRoehreModus) -> (f64, f64, f64, f64) {
        match m {
            PassivRoehreModus::Aus => (0.0, 0.0, 0.0, 0.0),
            PassivRoehreModus::Warm => (0.0125, 0.0055, 0.0010, 0.72),
            PassivRoehreModus::Heiss => (0.036, 0.017, 0.0040, 0.82),
        }
    }

    fn kanal_gewichte(k: PassivKanalModus) -> (f64, f64, f64) {
        match k {
            PassivKanalModus::Stereo => (1.0, 0.0, 0.0),
            PassivKanalModus::Mitte => (0.0, 1.0, 0.0),
            PassivKanalModus::Seite => (0.0, 0.0, 1.0),
        }
    }

    fn eq_aktualisieren(&mut self, sofort: bool) {
        self.dirty_eq = false;
        let satz = passiv_satz(&self.e, &self.entwerfer);
        let schritte = if sofort { 0 } else { (GLEIT_S * self.abtastrate).round() as u32 };
        if sofort {
            self.eq.setzen(&satz);
        } else {
            self.eq.ziel(&satz, schritte);
        }
    }

    fn tr_aktualisieren(&mut self, sofort: bool) {
        self.dirty_tr = false;
        let satz = uebertrager_satz(self.e.roehre, &self.entwerfer);
        let schritte = if sofort { 0 } else { (GLEIT_S * self.abtastrate).round() as u32 };
        if sofort {
            self.uebertrager.setzen(&satz);
        } else {
            self.uebertrager.ziel(&satz, schritte);
        }
        match self.e.roehre {
            PassivRoehreModus::Aus => {}
            PassivRoehreModus::Warm => {
                for r in &mut self.roehre {
                    r.konfigurieren(185.0, 4.2, 11_000.0);
                }
            }
            PassivRoehreModus::Heiss => {
                for r in &mut self.roehre {
                    r.konfigurieren(205.0, 5.2, 9_500.0);
                }
            }
        }
    }
}

impl Geraet for PassivEq1a {
    fn parameter(&mut self, id: u32, wert: f64) {
        use passiv_eq1a_param::*;
        if !wert.is_finite() {
            return;
        }
        self.e.setzen(id, wert);
        match id {
            LOW_FREQ | LOW_BOOST | LOW_ATTEN | HIGH_FREQ | HIGH_BOOST | BANDWIDTH | ATTEN_FREQ | HIGH_ATTEN | EQ_EIN => {
                self.dirty_eq = true;
            }
            ROEHRE => {
                self.dirty_tr = true;
                let (h2, h3, h5, pe) = Self::roehren_ziele(self.e.roehre);
                self.r_h2.ziel(h2);
                self.r_h3.ziel(h3);
                self.r_h5.ziel(h5);
                self.r_pe.ziel(pe);
            }
            MIX => self.r_mix.ziel(self.e.mix),
            KANAL => {
                let (ws, wm, wse) = Self::kanal_gewichte(self.e.kanal);
                self.r_w_stereo.ziel(ws);
                self.r_w_mitte.ziel(wm);
                self.r_w_seite.ziel(wse);
            }
            AUSGANG_DB => self.r_aus.ziel(linear(self.e.ausgang_db)),
            _ => {}
        }
    }

    fn einrasten(&mut self) {
        self.r_mix.setzen(self.e.mix);
        self.r_aus.setzen(linear(self.e.ausgang_db));
        let (h2, h3, h5, pe) = Self::roehren_ziele(self.e.roehre);
        self.r_h2.setzen(h2);
        self.r_h3.setzen(h3);
        self.r_h5.setzen(h5);
        self.r_pe.setzen(pe);
        let (ws, wm, wse) = Self::kanal_gewichte(self.e.kanal);
        self.r_w_stereo.setzen(ws);
        self.r_w_mitte.setzen(wm);
        self.r_w_seite.setzen(wse);
        self.eq_aktualisieren(true);
        self.tr_aktualisieren(true);
    }

    fn prozess(&mut self, l: &mut [f32], r: &mut [f32], _sidechain: Option<[&[f32]; 2]>, anzeige: &Anzeige) {
        if self.dirty_eq {
            self.eq_aktualisieren(false);
        }
        if self.dirty_tr {
            self.tr_aktualisieren(false);
        }
        let n = l.len().min(r.len());
        let mut spitze = 0.0f64;
        let mut satt_max = 0.0f64;

        let mut dry_l = [0.0f64; CHUNK];
        let mut dry_r = [0.0f64; CHUNK];
        let mut c0 = [0.0f64; CHUNK];
        let mut c1 = [0.0f64; CHUNK];
        let mut w_st = [0.0f64; CHUNK];
        let mut w_mi = [0.0f64; CHUNK];
        let mut w_se = [0.0f64; CHUNK];

        let mut off = 0;
        while off < n {
            let m = (n - off).min(CHUNK);
            for k in 0..m {
                let dl = if l[off + k].is_finite() { l[off + k] as f64 } else { 0.0 };
                let dr = if r[off + k].is_finite() { r[off + k] as f64 } else { 0.0 };
                dry_l[k] = dl;
                dry_r[k] = dr;
                let ws = self.r_w_stereo.weiter();
                let wm = self.r_w_mitte.weiter();
                let wse = self.r_w_seite.weiter();
                w_st[k] = ws;
                w_mi[k] = wm;
                w_se[k] = wse;
                // Kanal 0 trägt L (Stereo) bzw. M (Mitte); Kanal 1 trägt R (Stereo) bzw. S (Seite)
                let mid = 0.5 * (dl + dr);
                let side = 0.5 * (dl - dr);
                c0[k] = ws * dl + wm * mid;
                c1[k] = ws * dr + wse * side;
            }

            // 1. Passives EQ-Netzwerk & Übertrager-Kontur (Stereo-Kaskaden, Zero-Alloc)
            self.eq.prozess_stereo(&mut c0[..m], &mut c1[..m]);
            self.uebertrager.prozess_stereo(&mut c0[..m], &mut c1[..m]);

            // 2. Röhren-Aufholstufe, M/S-Rückmatrix, Parallel-Mix & Ausgangs-Trim
            for k in 0..m {
                let mix = self.r_mix.weiter();
                let aus = self.r_aus.weiter();
                let rp = RoehrenParam {
                    h2: self.r_h2.weiter(),
                    h3: self.r_h3.weiter(),
                    h5: self.r_h5.weiter(),
                    pegel_einfluss: self.r_pe.weiter(),
                };
                let ws = w_st[k];
                let wm = w_mi[k];
                let wse = w_se[k];

                let rp0 = if ws + wm > 1e-4 { rp } else { RoehrenParam::default() };
                let rp1 = if ws + wse > 1e-4 { rp } else { RoehrenParam::default() };
                let y0 = c0[k] + self.roehre[0].schritt(c0[k], rp0);
                let y1 = c1[k] + self.roehre[1].schritt(c1[k], rp1);

                let mid = 0.5 * (dry_l[k] + dry_r[k]);
                let side = 0.5 * (dry_l[k] - dry_r[k]);
                let wet_l = ws * y0 + wm * (y0 + side) + wse * (mid + y1);
                let wet_r = ws * y1 + wm * (y0 - side) + wse * (mid - y1);

                let out_l = (dry_l[k] + (wet_l - dry_l[k]) * mix) * aus;
                let out_r = (dry_r[k] + (wet_r - dry_r[k]) * mix) * aus;

                let sp = out_l.abs().max(out_r.abs());
                if sp > spitze {
                    spitze = sp;
                }
                if rp.aktiv() {
                    let drive = (sp * (rp.h2 + rp.h3) * 28.0).clamp(0.0, 1.0);
                    if drive > satt_max {
                        satt_max = drive;
                    }
                }

                l[off + k] = if out_l.is_finite() { out_l as f32 } else { 0.0 };
                r[off + k] = if out_r.is_finite() { out_r as f32 } else { 0.0 };
            }
            off += m;
        }

        // Ausklang-Reste unter −240 dBFS beruhigen → echte Stille exakt 0.0
        self.eq.beruhigen(1.0e-12);
        self.uebertrager.beruhigen(1.0e-12);
        for ch in 0..2 {
            self.roehre[ch].beruhigen();
        }

        anzeige.passiv_eq1a.aus_spitze.anheben(spitze as f32);
        anzeige.passiv_eq1a.saettigung.setzen(satt_max as f32);
        anzeige.passiv_eq1a.aktiv.store(spitze > 1.0e-6, Ordering::Relaxed);
    }

    fn zuruecksetzen(&mut self) {
        self.eq.zuruecksetzen();
        self.uebertrager.zuruecksetzen();
        for ch in 0..2 {
            self.roehre[ch].zuruecksetzen();
        }
    }

    fn latenz(&self) -> usize {
        0
    }
}
