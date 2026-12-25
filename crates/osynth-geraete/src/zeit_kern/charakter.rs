//! Charakter- und Vintage-Stufen für Zeit- & Modulationseffekte:
//! * [`TapeStufe`]: asymmetrische Bandsättigung, Kopf-EQ / HF-Roll-Off, Wow & Flutter.
//! * [`BbdStufe`]: warmes BBD-Tiefpass-Roll-Off, weiche Compander-Dynamik, analoge Wärme.
//! * [`VintageDigitalStufe`]: 1970s / 1980s / Lo-Fi Bandbreitenbegrenzung & sanfte Körnigkeit.
//! * [`FeedbackLimiter`]: transparente Begrenzung & musikalische Selbstoszillation (bis 115 % Feedback).
use super::modulation::{DcBlocker, EinpolHochpass, EinpolTiefpass, MehrphasenLfo, TptSvf};
use super::verzoegerung::bereinigen;

/// Vorberechnete Parameter für [`asymmetrisch_tanh`] (spart das doppelte `tanh` & die Division
/// je Kanal/Leitung bei gleichem Antrieb und Vorspannung).
#[derive(Clone, Copy, Debug)]
pub struct AsymTanh {
    a: f64,
    b: f64,
    ruhe: f64,
    inv_norm: f64,
    aktiv: bool,
}

impl AsymTanh {
    #[inline]
    pub fn neu(antrieb: f64, vorspannung: f64) -> Self {
        let a = antrieb.clamp(0.0, 6.0);
        if a < 1e-6 {
            return AsymTanh { a: 0.0, b: 0.0, ruhe: 0.0, inv_norm: 1.0, aktiv: false };
        }
        let b = vorspannung.clamp(-0.5, 0.5);
        let ruhe = (a * b).tanh();
        let norm = (a * (1.0 - ruhe * ruhe)).max(1e-6);
        AsymTanh { a, b, ruhe, inv_norm: 1.0 / norm, aktiv: true }
    }

    #[inline]
    pub fn schritt(&self, x: f64) -> f64 {
        let x = bereinigen(x);
        if !self.aktiv {
            return x;
        }
        ((self.a * (x + self.b)).tanh() - self.ruhe) * self.inv_norm
    }
}

/// Weiche asymmetrische Sättigung (erzeugt warme gerade 2. + ungerade 3. Harmonische) mit
/// Kleinsignal-Verstärkung ≈ 1.
#[inline]
pub fn asymmetrisch_tanh(x: f64, antrieb: f64, vorspannung: f64) -> f64 {
    AsymTanh::neu(antrieb, vorspannung).schritt(x)
}

/// Bandmaschinen-Charakterstufe (Stereo): asymmetrische Bandsättigung, Kopf-EQ, HF-Roll-Off,
/// plus organisches Wow (~0,45 Hz) und Flutter (~5,6 Hz) als Modulations-Offset in Millisekunden.
#[derive(Clone, Debug)]
pub struct TapeStufe {
    dc: [DcBlocker; 2],
    kopf_lp: [EinpolTiefpass; 2],
    kopf_bump: [EinpolTiefpass; 2],
    wow_lfo: MehrphasenLfo,
    flutter_lfo: MehrphasenLfo,
    abtastrate: f64,
}

impl TapeStufe {
    pub fn neu(abtastrate: f64) -> Self {
        let sr = abtastrate.max(1000.0);
        TapeStufe {
            dc: [DcBlocker::neu(sr), DcBlocker::neu(sr)],
            kopf_lp: [EinpolTiefpass::neu(7200.0, sr), EinpolTiefpass::neu(7200.0, sr)],
            kopf_bump: [EinpolTiefpass::neu(110.0, sr), EinpolTiefpass::neu(110.0, sr)],
            wow_lfo: MehrphasenLfo::neu(0.13),
            flutter_lfo: MehrphasenLfo::neu(0.47),
            abtastrate: sr,
        }
    }

    /// Rechnet ein Stereo-Sample durch die Band-Sättigung und den Tonkopf-EQ.
    /// `staerke`: `0.0..=1.0` (steuert Sättigungs-Antrieb und Kopf-Wärme).
    #[inline]
    pub fn schritt(&mut self, l: f64, r: f64, staerke: f64) -> (f64, f64) {
        let s = staerke.clamp(0.0, 1.0);
        let sat_k = AsymTanh::neu(0.65 + 1.15 * s, 0.10 * s);
        let bump = 0.12 * s;
        let mut out = [0.0; 2];
        for (ch, x) in [l, r].into_iter().enumerate() {
            let sat = self.dc[ch].schritt(sat_k.schritt(x));
            // Dezenter Kopf-Bass-Bump (+~1 dB unter 110 Hz) und sanfter Höhen-Roll-Off
            let tief = self.kopf_bump[ch].schritt(sat);
            let warm = sat + bump * tief;
            out[ch] = self.kopf_lp[ch].schritt(warm);
        }
        (out[0], out[1])
    }

    /// Liefert den organischen Wow-&-Flutter-Versatz `(ms_l, ms_r)` für dieses Sample und rückt die
    /// internen Band-LFOs weiter.
    #[inline]
    pub fn wow_flutter_ms(&mut self, intensitaet: f64) -> (f64, f64) {
        use std::f64::consts::TAU;
        // Vorberechnete (sin, cos) für Versatz 0,18 (Drift) und 0,31 (Sinus)
        const WOW_OFF: [(f64, f64); 3] = [
            (0.904_827_052_466_019_6, 0.425_779_291_565_072_7),      // TAU * 0.18
            (0.999_867_295_212_531_1, 0.016_290_855_237_796_25),     // TAU * 0.18 * 1.37
            (0.617_484_605_421_120_6, -0.786_582_965_788_174_6),     // TAU * 0.18 * 2.19
        ];
        const FLUT_OFF: (f64, f64) = (0.929_776_485_888_251_5, -0.368_124_552_684_677_9); // TAU * 0.31
        let k = intensitaet.clamp(0.0, 1.0);
        self.wow_lfo.weiter(0.47, self.abtastrate);
        self.flutter_lfo.weiter(5.85, self.abtastrate);
        let wb = self.wow_lfo.drift_basis();
        let wl = 0.55 * wb[0].0 + 0.30 * wb[1].0 + 0.15 * wb[2].0;
        let wr = MehrphasenLfo::drift_aus_basis(&wb, &WOW_OFF);
        let (fl, fc) = (TAU * self.flutter_lfo.phase()).sin_cos();
        let fr = fl * FLUT_OFF.1 + fc * FLUT_OFF.0;
        let ms_l = k * (wl * 1.15 + fl * 0.16);
        let ms_r = k * (wr * 1.15 + fr * 0.16);
        (ms_l, ms_r)
    }

    /// O(1)-Phasenfortschritt über `n` stille Samples (bewahrt Wow/Flutter-Phasen).
    #[inline]
    pub fn vorruecken_stille(&mut self, n: usize) {
        if n > 0 {
            self.wow_lfo.weiter_n(0.47, self.abtastrate, n);
            self.flutter_lfo.weiter_n(5.85, self.abtastrate, n);
        }
    }

    /// Aktueller Wow-&-Flutter-Versatz ohne LFO-Fortschritt (für Stille-Anzeige).
    #[inline]
    pub fn wow_flutter_ms_lesen(&self, intensitaet: f64) -> (f64, f64) {
        use std::f64::consts::TAU;
        const WOW_OFF: [(f64, f64); 3] = [
            (0.904_827_052_466_019_6, 0.425_779_291_565_072_7),
            (0.999_867_295_212_531_1, 0.016_290_855_237_796_25),
            (0.617_484_605_421_120_6, -0.786_582_965_788_174_6),
        ];
        const FLUT_OFF: (f64, f64) = (0.929_776_485_888_251_5, -0.368_124_552_684_677_9);
        let k = intensitaet.clamp(0.0, 1.0);
        let wb = self.wow_lfo.drift_basis();
        let wl = 0.55 * wb[0].0 + 0.30 * wb[1].0 + 0.15 * wb[2].0;
        let wr = MehrphasenLfo::drift_aus_basis(&wb, &WOW_OFF);
        let (fl, fc) = (TAU * self.flutter_lfo.phase()).sin_cos();
        let fr = fl * FLUT_OFF.1 + fc * FLUT_OFF.0;
        (k * (wl * 1.15 + fl * 0.16), k * (wr * 1.15 + fr * 0.16))
    }

    #[inline]
    pub fn still(&self) -> bool {
        (0..2).all(|i| self.dc[i].still() && self.kopf_lp[i].still() && self.kopf_bump[i].still())
    }

    /// Leert nur die Filterzustände (bewahrt Wow/Flutter-Phasen).
    pub fn filter_leeren(&mut self) {
        for i in 0..2 {
            self.dc[i].zuruecksetzen();
            self.kopf_lp[i].zuruecksetzen();
            self.kopf_bump[i].zuruecksetzen();
        }
    }

    pub fn zuruecksetzen(&mut self) {
        self.filter_leeren();
        self.wow_lfo.zuruecksetzen(0.13);
        self.flutter_lfo.zuruecksetzen(0.47);
    }
}

/// Analoge BBD-Charakterstufe (Bucket-Brigade Device, Stereo):
/// warmes 2-Pol-Tiefpass-Roll-Off (~3,6 kHz), weiche Compander-Dynamik und sanfte Analog-Sättigung.
/// Injiziert bei Stille kein Grundrauschen (Stille bleibt exakt 0).
#[derive(Clone, Debug)]
pub struct BbdStufe {
    lp: [TptSvf; 2],
    dc: [DcBlocker; 2],
    env: [f64; 2],
    a_att: f64,
    a_rel: f64,
}

impl BbdStufe {
    pub fn neu(abtastrate: f64) -> Self {
        let sr = abtastrate.max(1000.0);
        BbdStufe {
            lp: [TptSvf::neu(3600.0, 0.78, sr), TptSvf::neu(3600.0, 0.78, sr)],
            dc: [DcBlocker::neu(sr), DcBlocker::neu(sr)],
            env: [0.0; 2],
            a_att: 1.0 - (-1.0 / (0.008 * sr)).exp(),
            a_rel: 1.0 - (-1.0 / (0.095 * sr)).exp(),
        }
    }

    #[inline]
    pub fn schritt(&mut self, l: f64, r: f64) -> (f64, f64) {
        let sat_k = AsymTanh::neu(1.15, 0.06);
        let mut out = [0.0; 2];
        for (ch, x) in [l, r].into_iter().enumerate() {
            let x = bereinigen(x);
            let a_in = x.abs();
            let k = if a_in > self.env[ch] { self.a_att } else { self.a_rel };
            self.env[ch] = bereinigen(self.env[ch] + k * (a_in - self.env[ch]));
            // Sanfter Compander: verdichtet laute Spitzen leicht, bewahrt Wärme bei mittleren Pegeln
            let comp = 1.0 / (1.0 + 0.35 * self.env[ch]);
            let sat = sat_k.schritt(x * comp);
            let fil = self.lp[ch].tiefpass(sat);
            out[ch] = self.dc[ch].schritt(fil);
        }
        (out[0], out[1])
    }

    #[inline]
    pub fn still(&self) -> bool {
        (0..2).all(|i| self.lp[i].still() && self.dc[i].still() && self.env[i].abs() < 1e-18)
    }

    pub fn zuruecksetzen(&mut self) {
        for i in 0..2 {
            self.lp[i].zuruecksetzen();
            self.dc[i].zuruecksetzen();
            self.env[i] = 0.0;
        }
    }
}

/// Klangära für [`VintageDigitalStufe`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum VintageDigitalModus {
    /// Glasklar, volle Bandbreite, null Färbung (64-Bit „Jetzt“).
    #[default]
    Klar,
    /// 1970s (Lexicon 224 / EMT 250 Geist): interne ~13,4-kHz-Sample-Hold-Reduktion (~6,2 kHz
    /// Bandbreite), fühlbare 12-Bit-Körnigkeit, warmer Tiefmitten-Körper (+2,4 dB @ 360 Hz) und
    /// satte analoge Wandler-Wärme – bei Stille absolut rauschfrei.
    Era1970s,
    /// 1980s (Lexicon 480L / 80s-Studiohall): klarer Präsenz-/Air-Glanz (+3,0 dB um 3–8 kHz,
    /// seidiger Roll-Off bei ~13,6 kHz) und dezente 14-Bit-Griffigkeit.
    Era1980s,
    /// Vintage Lo-Fi (H-Delay-Geist): ~4,6 kHz Bandbegrenzung, Hochpass ~120 Hz, fühlbare Körnigkeit.
    LoFi,
}

/// Vintage-Digital-Klangstufe (Stereo): abtastrateninvariante Sample-Hold-Bandbreitenreduktion,
/// Ära-Voicing-Glocke, weiche Sättigung und pegelabhängige Quantisierungskörnigkeit ohne
/// Störrauschen bei Stille.
#[derive(Clone, Debug)]
pub struct VintageDigitalStufe {
    modus: VintageDigitalModus,
    lp_vor: [TptSvf; 2],
    lp: [TptSvf; 2],
    ton: [TptSvf; 2],
    ton_gain: f64,
    hp: [EinpolHochpass; 2],
    dc: [DcBlocker; 2],
    sh_rate: f64,
    sh_misch: f64,
    sh_phase: f64,
    sh_halt: [f64; 2],
    abtastrate: f64,
}

impl VintageDigitalStufe {
    pub fn neu(abtastrate: f64, modus: VintageDigitalModus) -> Self {
        let sr = abtastrate.max(1000.0);
        let mut s = VintageDigitalStufe {
            modus: VintageDigitalModus::Klar,
            lp_vor: [TptSvf::neu(18_000.0, 0.707, sr), TptSvf::neu(18_000.0, 0.707, sr)],
            lp: [TptSvf::neu(18_000.0, 0.707, sr), TptSvf::neu(18_000.0, 0.707, sr)],
            ton: [TptSvf::neu(1000.0, 0.8, sr), TptSvf::neu(1000.0, 0.8, sr)],
            ton_gain: 1.0,
            hp: [EinpolHochpass::neu(20.0, sr), EinpolHochpass::neu(20.0, sr)],
            dc: [DcBlocker::neu(sr), DcBlocker::neu(sr)],
            sh_rate: 0.0,
            sh_misch: 0.0,
            sh_phase: 0.0,
            sh_halt: [0.0; 2],
            abtastrate: sr,
        };
        s.modus_setzen(modus);
        s
    }

    pub fn modus_setzen(&mut self, modus: VintageDigitalModus) {
        if self.modus == modus {
            return;
        }
        self.modus = modus;
        let sr = self.abtastrate;
        match modus {
            VintageDigitalModus::Klar => {
                self.ton_gain = 1.0;
                self.sh_rate = 0.0;
                self.sh_misch = 0.0;
            }
            VintageDigitalModus::Era1970s => {
                // +2,4 dB warmer Tiefmitten-Körper um 360 Hz (220–600 Hz), ~13,4 kHz S&H + 6,1 kHz AA-Roll-Off
                self.ton_gain = 10.0f64.powf(2.4 / 20.0);
                self.sh_rate = 13_400.0;
                self.sh_misch = 0.65;
                for ch in 0..2 {
                    self.lp_vor[ch].setzen(6_400.0, 0.71, sr);
                    self.lp[ch].setzen(6_100.0, 0.78, sr);
                    self.ton[ch].setzen(360.0, 0.80, sr);
                    self.hp[ch].setzen(38.0, sr);
                }
            }
            VintageDigitalModus::Era1980s => {
                // +3,0 dB seidiger 80er-Präsenz-/Air-Glanz um 4,8 kHz (2,5–9 kHz), Roll-Off ~13,6 kHz
                self.ton_gain = 10.0f64.powf(3.0 / 20.0);
                self.sh_rate = 0.0;
                self.sh_misch = 0.0;
                for ch in 0..2 {
                    self.lp_vor[ch].setzen(16_000.0, 0.707, sr);
                    self.lp[ch].setzen(13_600.0, 0.71, sr);
                    self.ton[ch].setzen(4_800.0, 0.70, sr);
                    self.hp[ch].setzen(48.0, sr);
                }
            }
            VintageDigitalModus::LoFi => {
                self.ton_gain = 1.0;
                self.sh_rate = 0.0;
                self.sh_misch = 0.0;
                for ch in 0..2 {
                    self.lp_vor[ch].setzen(16_000.0, 0.707, sr);
                    self.lp[ch].setzen(4_600.0, 0.85, sr);
                    self.hp[ch].setzen(125.0, sr);
                }
            }
        }
    }

    /// Weiche Quantisierungskörnigkeit (companding-angelehnte Vintage-DAC-Kennlinie): deutlich
    /// spürbare 12-/14-Bit-Textur im Nutzpegel, blendet unterhalb von `1e-4` (−80 dBFS) sauber
    /// auf exakt 0 aus (null Leerlauf-Rauschen, null Ausklang-Zipper!).
    #[inline]
    fn weiche_koernung(x: f64, stufen: f64, misch: f64) -> f64 {
        let ax = x.abs();
        if ax < 1.0e-4 || misch <= 0.0 {
            return x;
        }
        let blende = ((ax - 1.0e-4) / 1.2e-3).clamp(0.0, 1.0);
        // Sanfte Kompression vor der Stufenrundung sorgt dafür, dass die Körnigkeit über den gesamten
        // musikalischen Arbeitsbereich (−36 bis −3 dBFS) gleichmäßig greifbar bleibt
        const MU: f64 = 12.0;
        const LN_1_PLUS_MU: f64 = 2.5649493574615367; // (1.0 + 12.0).ln()
        const INV_LN_1_PLUS_MU: f64 = 1.0 / LN_1_PLUS_MU;
        let k = (1.0 + MU * ax).ln() * INV_LN_1_PLUS_MU;
        let kq = (k * stufen).round() / stufen;
        let q = (((kq * LN_1_PLUS_MU).exp() - 1.0) * (1.0 / MU)).copysign(x);
        x + (q - x) * (misch * blende)
    }

    /// O(1)-Phasenfortschritt über `n` stille Samples bei leeren Filterzuständen (blockgrößen-invariant).
    #[inline]
    pub fn vorruecken_stille(&mut self, n: usize) {
        if self.modus != VintageDigitalModus::Klar && self.sh_rate > 0.0 && self.sh_misch > 0.0 && n > 0 {
            self.sh_phase = (self.sh_phase + (self.sh_rate / self.abtastrate) * n as f64).rem_euclid(1.0);
        }
    }

    #[inline]
    pub fn schritt(&mut self, l: f64, r: f64) -> (f64, f64) {
        if self.modus == VintageDigitalModus::Klar {
            return (bereinigen(l), bereinigen(r));
        }
        let (stufen, misch, drive, asym) = match self.modus {
            VintageDigitalModus::Klar => return (bereinigen(l), bereinigen(r)),
            VintageDigitalModus::Era1970s => (96.0, 0.65, 1.15, 0.06),
            VintageDigitalModus::Era1980s => (240.0, 0.45, 0.55, 0.03),
            VintageDigitalModus::LoFi => (192.0, 0.42, 0.95, 0.04),
        };
        let sh_aktiv = self.sh_rate > 0.0 && self.sh_misch > 0.0;
        let mut sh_takt = false;
        if sh_aktiv {
            self.sh_phase += self.sh_rate / self.abtastrate;
            if self.sh_phase >= 1.0 {
                self.sh_phase -= self.sh_phase.floor();
                sh_takt = true;
            }
        }
        let sat = AsymTanh::neu(drive, asym);
        let mut out = [0.0; 2];
        for (ch, x) in [l, r].into_iter().enumerate() {
            let x = bereinigen(x);
            let mut y = self.hp[ch].schritt(x);
            if sh_aktiv {
                let pre = self.lp_vor[ch].tiefpass(y);
                if sh_takt {
                    self.sh_halt[ch] = pre;
                }
                y = pre + (self.sh_halt[ch] - pre) * self.sh_misch;
            }
            y = sat.schritt(y);
            y = Self::weiche_koernung(y, stufen, misch);
            if (self.ton_gain - 1.0).abs() > 1e-4 {
                y = self.ton[ch].glocke(y, self.ton_gain);
            }
            let f = self.lp[ch].tiefpass(y);
            out[ch] = self.dc[ch].schritt(f);
        }
        (out[0], out[1])
    }

    #[inline]
    pub fn still(&self) -> bool {
        (0..2).all(|i| {
            self.lp_vor[i].still()
                && self.lp[i].still()
                && self.ton[i].still()
                && self.hp[i].still()
                && self.dc[i].still()
                && self.sh_halt[i].abs() < 1e-18
        })
    }

    /// Leert Filter- und S&H-Zustände, bewahrt aber `sh_phase`.
    pub fn filter_leeren(&mut self) {
        self.sh_halt = [0.0; 2];
        for i in 0..2 {
            self.lp_vor[i].zuruecksetzen();
            self.lp[i].zuruecksetzen();
            self.ton[i].zuruecksetzen();
            self.hp[i].zuruecksetzen();
            self.dc[i].zuruecksetzen();
        }
    }

    pub fn zuruecksetzen(&mut self) {
        self.sh_phase = 0.0;
        self.filter_leeren();
    }
}

/// Sanfter Feedback-Limiter + DC-Schutz für Rückkopplungsschleifen bis > 100 % (z. B. 115 % Dub-Delay
/// oder Freeze-Modi): unterhalb von 0,72 komplett transparent, darüber samtige Sättigung und
/// automatische Pegelberuhigung gegen Durchgehen und Clipping.
#[derive(Clone, Copy, Debug)]
pub struct FeedbackLimiter {
    dc: [DcBlocker; 2],
    rms: f64,
    a_att: f64,
    a_rel: f64,
    decke: f64,
}

impl FeedbackLimiter {
    pub fn neu(abtastrate: f64, decke: f64) -> Self {
        let sr = abtastrate.max(1000.0);
        FeedbackLimiter {
            dc: [DcBlocker::neu(sr), DcBlocker::neu(sr)],
            rms: 0.0,
            a_att: 1.0 - (-1.0 / (0.004 * sr)).exp(),
            a_rel: 1.0 - (-1.0 / (0.140 * sr)).exp(),
            decke: decke.clamp(0.5, 2.0),
        }
    }

    #[inline]
    fn weiche_decke(x: f64, decke: f64) -> f64 {
        let knie = 0.72 * decke;
        let ax = x.abs();
        if ax <= knie {
            x
        } else {
            let rest = decke - knie;
            let u = (ax - knie) / rest;
            (knie + rest * u.tanh()).copysign(x)
        }
    }

    #[inline]
    pub fn schritt(&mut self, l: f64, r: f64) -> (f64, f64) {
        let l = self.dc[0].schritt(l);
        let r = self.dc[1].schritt(r);
        let p = 0.5 * (l * l + r * r);
        let k = if p > self.rms { self.a_att } else { self.a_rel };
        self.rms = bereinigen(self.rms + k * (p - self.rms));
        // Quadrat-Schwelle spart `sqrt()` + `powf()` auf fast allen Samples
        let ziel_amp = 0.75 * self.decke;
        let g = if self.rms > ziel_amp * ziel_amp {
            (ziel_amp / self.rms.sqrt()).powf(0.65)
        } else {
            1.0
        };
        (
            Self::weiche_decke(l * g, self.decke),
            Self::weiche_decke(r * g, self.decke),
        )
    }

    #[inline]
    pub fn still(&self) -> bool {
        self.dc[0].still() && self.dc[1].still() && self.rms < 1e-36
    }

    pub fn zuruecksetzen(&mut self) {
        self.dc[0].zuruecksetzen();
        self.dc[1].zuruecksetzen();
        self.rms = 0.0;
    }
}

/// Analoge JFET-Charakterstufe (Stereo, MXR Phase 90 / JFET-Verstärker-Geist):
///
/// Griffige asymmetrische JFET-Sättigung (2. + 3. Harmonische), dezenter Mitten-Präsenz-Schub
/// (~1,5 kHz, +2,2 dB) und straffes Bass-Aufräumen (~45 Hz). Bei Stille exakt `0,0` (null
/// Eigenrauschen).
#[derive(Clone, Debug)]
pub struct FetStufe {
    praesenz: [TptSvf; 2],
    hp: [EinpolHochpass; 2],
    lp: [EinpolTiefpass; 2],
    dc: [DcBlocker; 2],
    praesenz_gain: f64,
}

impl FetStufe {
    pub fn neu(abtastrate: f64) -> Self {
        let sr = abtastrate.max(1000.0);
        FetStufe {
            praesenz: [TptSvf::neu(1550.0, 0.90, sr), TptSvf::neu(1550.0, 0.90, sr)],
            hp: [EinpolHochpass::neu(42.0, sr), EinpolHochpass::neu(42.0, sr)],
            lp: [EinpolTiefpass::neu(13_500.0, sr), EinpolTiefpass::neu(13_500.0, sr)],
            dc: [DcBlocker::neu(sr), DcBlocker::neu(sr)],
            praesenz_gain: 10.0f64.powf(2.2 / 20.0),
        }
    }

    #[inline]
    pub fn schritt(&mut self, l: f64, r: f64, staerke: f64) -> (f64, f64) {
        let s = staerke.clamp(0.0, 1.0);
        let sat_k = AsymTanh::neu(0.85 + 1.45 * s, 0.14 * s);
        let g = 1.0 + (self.praesenz_gain - 1.0) * (0.55 + 0.45 * s);
        let mut out = [0.0; 2];
        for (ch, x) in [l, r].into_iter().enumerate() {
            let x = self.hp[ch].schritt(bereinigen(x));
            let sat = self.dc[ch].schritt(sat_k.schritt(x));
            let eq = self.praesenz[ch].glocke(sat, g);
            out[ch] = self.lp[ch].schritt(eq);
        }
        (out[0], out[1])
    }

    #[inline]
    pub fn still(&self) -> bool {
        (0..2).all(|i| self.praesenz[i].still() && self.hp[i].still() && self.lp[i].still() && self.dc[i].still())
    }

    pub fn zuruecksetzen(&mut self) {
        for i in 0..2 {
            self.praesenz[i].zuruecksetzen();
            self.hp[i].zuruecksetzen();
            self.lp[i].zuruecksetzen();
            self.dc[i].zuruecksetzen();
        }
    }
}

/// Analoge Opto-Warm-Charakterstufe (Stereo, Univibe / Mutron Photozellen-Geist):
///
/// Sanfte Lampen-/LDR-Sättigung mit warmer 2. Harmonischer, samtiger Tiefmitten-Wärme
/// (+2,6 dB @ 320 Hz) und seidigem analogem Höhen-Roll-Off (~5,4 kHz). Bei Stille exakt `0,0`.
#[derive(Clone, Debug)]
pub struct OptoStufe {
    koerper: [TptSvf; 2],
    lp: [TptSvf; 2],
    dc: [DcBlocker; 2],
    koerper_gain: f64,
}

impl OptoStufe {
    pub fn neu(abtastrate: f64) -> Self {
        let sr = abtastrate.max(1000.0);
        OptoStufe {
            koerper: [TptSvf::neu(320.0, 0.78, sr), TptSvf::neu(320.0, 0.78, sr)],
            lp: [TptSvf::neu(5400.0, 0.72, sr), TptSvf::neu(5400.0, 0.72, sr)],
            dc: [DcBlocker::neu(sr), DcBlocker::neu(sr)],
            koerper_gain: 10.0f64.powf(2.6 / 20.0),
        }
    }

    #[inline]
    pub fn schritt(&mut self, l: f64, r: f64, staerke: f64) -> (f64, f64) {
        let s = staerke.clamp(0.0, 1.0);
        let sat_k = AsymTanh::neu(0.75 + 1.25 * s, 0.18 * s);
        let g = 1.0 + (self.koerper_gain - 1.0) * (0.60 + 0.40 * s);
        let mut out = [0.0; 2];
        for (ch, x) in [l, r].into_iter().enumerate() {
            let sat = self.dc[ch].schritt(sat_k.schritt(bereinigen(x)));
            let warm = self.koerper[ch].glocke(sat, g);
            out[ch] = self.lp[ch].tiefpass(warm);
        }
        (out[0], out[1])
    }

    #[inline]
    pub fn still(&self) -> bool {
        (0..2).all(|i| self.koerper[i].still() && self.lp[i].still() && self.dc[i].still())
    }

    pub fn zuruecksetzen(&mut self) {
        for i in 0..2 {
            self.koerper[i].zuruecksetzen();
            self.lp[i].zuruecksetzen();
            self.dc[i].zuruecksetzen();
        }
    }
}
