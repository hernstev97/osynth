//! Charakter- und Vintage-Stufen für Zeit- & Modulationseffekte:
//! * [`TapeStufe`]: asymmetrische Bandsättigung, Kopf-EQ / HF-Roll-Off, Wow & Flutter.
//! * [`BbdStufe`]: warmes BBD-Tiefpass-Roll-Off, weiche Compander-Dynamik, analoge Wärme.
//! * [`VintageDigitalStufe`]: 1970s / 1980s / Lo-Fi Bandbreitenbegrenzung & sanfte Körnigkeit.
//! * [`FeedbackLimiter`]: transparente Begrenzung & musikalische Selbstoszillation (bis 115 % Feedback).
use super::modulation::{DcBlocker, EinpolHochpass, EinpolTiefpass, LfoWelle, MehrphasenLfo, TptSvf};
use super::verzoegerung::bereinigen;

/// Weiche asymmetrische Sättigung (erzeugt warme gerade 2. + ungerade 3. Harmonische) mit
/// Kleinsignal-Verstärkung ≈ 1.
#[inline]
pub fn asymmetrisch_tanh(x: f64, antrieb: f64, vorspannung: f64) -> f64 {
    let x = bereinigen(x);
    let a = antrieb.clamp(0.0, 6.0);
    if a < 1e-6 {
        return x;
    }
    let b = vorspannung.clamp(-0.5, 0.5);
    let ruhe = (a * b).tanh();
    // Ableitung an x = 0 ist a * sech²(a*b) = a * (1 - ruhe²)
    let norm = (a * (1.0 - ruhe * ruhe)).max(1e-6);
    ((a * (x + b)).tanh() - ruhe) / norm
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
        let antrieb = 0.65 + 1.15 * s;
        let bias = 0.10 * s;
        let bump = 0.12 * s;
        let mut out = [0.0; 2];
        for (ch, x) in [l, r].into_iter().enumerate() {
            let sat = self.dc[ch].schritt(asymmetrisch_tanh(x, antrieb, bias));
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
        let k = intensitaet.clamp(0.0, 1.0);
        self.wow_lfo.weiter(0.47, self.abtastrate);
        self.flutter_lfo.weiter(5.85, self.abtastrate);
        let wl = self.wow_lfo.wert(LfoWelle::Drift, 0.0);
        let wr = self.wow_lfo.wert(LfoWelle::Drift, 0.18);
        let fl = self.flutter_lfo.wert(LfoWelle::Sinus, 0.0);
        let fr = self.flutter_lfo.wert(LfoWelle::Sinus, 0.31);
        let ms_l = k * (wl * 1.15 + fl * 0.16);
        let ms_r = k * (wr * 1.15 + fr * 0.16);
        (ms_l, ms_r)
    }

    pub fn zuruecksetzen(&mut self) {
        for i in 0..2 {
            self.dc[i].zuruecksetzen();
            self.kopf_lp[i].zuruecksetzen();
            self.kopf_bump[i].zuruecksetzen();
        }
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
        let mut out = [0.0; 2];
        for (ch, x) in [l, r].into_iter().enumerate() {
            let x = bereinigen(x);
            let a_in = x.abs();
            let k = if a_in > self.env[ch] { self.a_att } else { self.a_rel };
            self.env[ch] = bereinigen(self.env[ch] + k * (a_in - self.env[ch]));
            // Sanfter Compander: verdichtet laute Spitzen leicht, bewahrt Wärme bei mittleren Pegeln
            let comp = 1.0 / (1.0 + 0.35 * self.env[ch]);
            let sat = asymmetrisch_tanh(x * comp, 1.15, 0.06);
            let fil = self.lp[ch].tiefpass(sat);
            out[ch] = self.dc[ch].schritt(fil);
        }
        (out[0], out[1])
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
    /// 1970s (frühe Digitalgeräte): ~8,5 kHz Bandbegrenzung, warme weiche 12-Bit-Körnigkeit.
    Era1970s,
    /// 1980s (klassische Studio-Digitalprozessoren): ~14,5 kHz Bandbreite, seidige 16-Bit-Kante.
    Era1980s,
    /// Vintage Lo-Fi (H-Delay-Geist): ~4,6 kHz Bandbegrenzung, Hochpass ~120 Hz, fühlbare Körnigkeit.
    LoFi,
}

/// Vintage-Digital-Klangstufe (Stereo): Bandbegrenzung + weiche, signalabhängige
/// Quantisierungskörnigkeit ohne hartes digitales Clipping und ohne Störrauschen bei Stille.
#[derive(Clone, Debug)]
pub struct VintageDigitalStufe {
    modus: VintageDigitalModus,
    lp: [TptSvf; 2],
    hp: [EinpolHochpass; 2],
    dc: [DcBlocker; 2],
    abtastrate: f64,
}

impl VintageDigitalStufe {
    pub fn neu(abtastrate: f64, modus: VintageDigitalModus) -> Self {
        let sr = abtastrate.max(1000.0);
        let mut s = VintageDigitalStufe {
            modus: VintageDigitalModus::Klar,
            lp: [TptSvf::neu(18_000.0, 0.707, sr), TptSvf::neu(18_000.0, 0.707, sr)],
            hp: [EinpolHochpass::neu(20.0, sr), EinpolHochpass::neu(20.0, sr)],
            dc: [DcBlocker::neu(sr), DcBlocker::neu(sr)],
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
            VintageDigitalModus::Klar => {}
            VintageDigitalModus::Era1970s => {
                for ch in 0..2 {
                    self.lp[ch].setzen(8_500.0, 0.72, sr);
                    self.hp[ch].setzen(38.0, sr);
                }
            }
            VintageDigitalModus::Era1980s => {
                for ch in 0..2 {
                    self.lp[ch].setzen(14_800.0, 0.707, sr);
                    self.hp[ch].setzen(22.0, sr);
                }
            }
            VintageDigitalModus::LoFi => {
                for ch in 0..2 {
                    self.lp[ch].setzen(4_600.0, 0.85, sr);
                    self.hp[ch].setzen(125.0, sr);
                }
            }
        }
    }

    /// Weiche Quantisierungskörnigkeit: mischt eine sanft geglättete Treppenfunktion bei, die bei
    /// sehr kleinen Pegeln (`|x| < 1e-4`) auf 0 ausblendet (kein Brummen/Zippen bei Stille!).
    #[inline]
    fn weiche_koernung(x: f64, stufen: f64, misch: f64) -> f64 {
        let ax = x.abs();
        if ax < 1.0e-5 || misch <= 0.0 {
            return x;
        }
        let blende = ((ax - 1.0e-5) / 2.0e-4).clamp(0.0, 1.0);
        let q = (x * stufen).round() / stufen;
        x + (q - x) * (misch * blende)
    }

    #[inline]
    pub fn schritt(&mut self, l: f64, r: f64) -> (f64, f64) {
        if self.modus == VintageDigitalModus::Klar {
            return (bereinigen(l), bereinigen(r));
        }
        let (stufen, misch, drive) = match self.modus {
            VintageDigitalModus::Klar => return (bereinigen(l), bereinigen(r)),
            VintageDigitalModus::Era1970s => (1536.0, 0.22, 0.55),
            VintageDigitalModus::Era1980s => (8192.0, 0.12, 0.25),
            VintageDigitalModus::LoFi => (384.0, 0.36, 0.95),
        };
        let mut out = [0.0; 2];
        for (ch, x) in [l, r].into_iter().enumerate() {
            let x = bereinigen(x);
            let h = self.hp[ch].schritt(x);
            let s = asymmetrisch_tanh(h, drive, 0.04);
            let q = Self::weiche_koernung(s, stufen, misch);
            let f = self.lp[ch].tiefpass(q);
            out[ch] = self.dc[ch].schritt(f);
        }
        (out[0], out[1])
    }

    pub fn zuruecksetzen(&mut self) {
        for i in 0..2 {
            self.lp[i].zuruecksetzen();
            self.hp[i].zuruecksetzen();
            self.dc[i].zuruecksetzen();
        }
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
        let rms_amp = self.rms.sqrt();
        // Sanfter automatischer Rückregel-Faktor, sobald der Dauerpegel im Loop über 0,75 * Decke steigt
        let ziel_amp = 0.75 * self.decke;
        let g = if rms_amp > ziel_amp {
            (ziel_amp / rms_amp).powf(0.65)
        } else {
            1.0
        };
        (
            Self::weiche_decke(l * g, self.decke),
            Self::weiche_decke(r * g, self.decke),
        )
    }

    pub fn zuruecksetzen(&mut self) {
        self.dc[0].zuruecksetzen();
        self.dc[1].zuruecksetzen();
        self.rms = 0.0;
    }
}
