//! OSYNTH Echo (OSY-125): Flaggschiff-Delay auf Basis von [`crate::zeit_kern`].
//!
//! * 5 echte Klang-Charaktere im Feedback-Pfad: `Digital`, `Tape` (Bandsättigung + Kopf-EQ +
//!   Wow/Flutter), `Analog` (BBD-Roll-Off + Compander), `VintageLoFi` (Bandbegrenzung + 12-Bit-
//!   Körnigkeit), `FreqShift` (echter Hilbert-Einseitenband-Frequenzschieber in Hz, Vorbild Echobode).
//! * 4 Stereo-Modi: `Gelinkt`, `Dual`, `PingPong`, `MidSide`.
//! * Tempo-Sync (`1/32 T … 2 Takte`) oder freie ms (`1…4000 ms`), Groove/Feel, Shuffle, Stereo-Spread.
//! * Umschaltbares Zeitänderungs-Handling: `Band` (Tape-Repitch-Slew) vs. `Sanft` (Dual-Tap-Crossfade).
//! * Feedback bis 115 % sicher durch [`FeedbackLimiter`] + [`DcBlocker`] für musikalische Selbstoszillation.
//! * Resonantes Feedback-HP/LP (64-Bit-TPT-SVF), Diffusion/Smear, Modulation, Ducking, Freeze/Hold.
//!
//! ## Echtzeit-Vertrag
//! Reserviert Speicher ausschließlich in [`Delay::neu`]; [`Geraet::prozess`] ist streng
//! allokationsfrei (`assert_no_alloc`), 64-Bit-intern, blockgrößen-invariant (inkl. Blockgröße 1),
//! denormalgeschützt und selbstheilend gegen `NaN`/`Inf`.
use crate::bausteine::denormal;
use crate::bausteine::glaettung::{Einpol, db_zu_faktor};
use crate::zeit_kern::verzoegerung::bereinigen;
use crate::zeit_kern::{
    BbdStufe, DiffusorKette4, DuckingFolger, FeedbackLimiter, GleitVerzoegerung, HilbertFreqShifter,
    MehrphasenLfo, TapeStufe, TptSvf, VintageDigitalModus, VintageDigitalStufe, ZeitWechselModus,
};
use crate::{Anzeige, AtomF32, Geraet};
use osynth_modell::delay::{
    DelayCharakter, DelayEinstellung, DelayStereoModus, DelayZeitWechsel, delay_param,
};
use std::f64::consts::FRAC_1_SQRT_2;
use std::sync::atomic::{AtomicBool, Ordering};

/// Anzeige-Daten von OSYNTH Echo für die Oberfläche (Audio-Thread schreibt, UI liest lockfrei).
pub struct DelayAnzeige {
    /// Wet-Signalspitze links/rechts seit dem letzten Lesen (`tauschen(0.0)`)
    pub wet_spitze: [AtomF32; 2],
    /// Aktuelle effektive Verzögerungszeit Links / Rechts in Millisekunden (inkl. Tempo-Sync)
    pub zeit_ms: [AtomF32; 2],
    /// Aktuelle Ducking-Pegelminderung in dB (≥ 0)
    pub ducking_db: AtomF32,
    /// Läuft gerade hörbares Echo-Signal (für 0-Hz-Idle)
    pub aktiv: AtomicBool,
}

impl DelayAnzeige {
    pub fn neu() -> Self {
        DelayAnzeige {
            wet_spitze: [AtomF32::neu(0.0), AtomF32::neu(0.0)],
            zeit_ms: [AtomF32::neu(375.0), AtomF32::neu(500.0)],
            ducking_db: AtomF32::neu(0.0),
            aktiv: AtomicBool::new(false),
        }
    }
}

/// Maximal unterstützte Verzögerung in Sekunden (4,0 s + Reserven für Spread/Groove/Modulation).
const MAX_VERZ_S: f64 = 4.25;

/// Das DSP-Gerät OSYNTH Echo (`OSY-125`).
pub struct Delay {
    sr: f64,
    einstellung: DelayEinstellung,
    bpm: f64,
    // Zwei fraktionelle Delay-Lines mit umschaltbarem Repitch / Dual-Tap-Crossfade
    verz: [GleitVerzoegerung; 2],
    // Rückkopplungs-Register
    fb_zustand: [f64; 2],
    // Geglättete Parameter
    g_dry: Einpol,
    g_wet: Einpol,
    g_feedback: Einpol,
    g_mod_tiefe: Einpol,
    g_diffusion: Einpol,
    g_freq_shift: Einpol,
    g_ducking: Einpol,
    g_ausgang: Einpol,
    g_freeze_in: Einpol,
    // Feedback-Filter (64-Bit TPT-SVF mit Resonanz)
    fb_hp: [TptSvf; 2],
    fb_lp: [TptSvf; 2],
    // Klang-Charaktere im Feedback-Pfad
    tape: TapeStufe,
    bbd: BbdStufe,
    lofi: VintageDigitalStufe,
    freq_shifter: HilbertFreqShifter,
    // Diffusion / Smear
    smear: [DiffusorKette4; 2],
    // LFO für Zeit-Modulation & Diffusion
    lfo: MehrphasenLfo,
    // Schutz & Selbstoszillations-Bändigung + Ducking
    fb_lim: FeedbackLimiter,
    ducking: DuckingFolger,
    // Blockgrößen-invarianter Samplezähler
    sample_zaehler: u64,
    koeff_schmutzig: bool,
    hat_signal: bool,
    stille_proben: u32,
}

impl Delay {
    pub fn neu(abtastrate: f64, _max_block: usize) -> Self {
        let sr = abtastrate.max(8000.0);
        let e = DelayEinstellung::default();
        let max_s = (MAX_VERZ_S * sr).ceil() as usize;
        let wechsel = Self::wechsel_modus(e.zeit_wechsel);
        let mut d = Delay {
            sr,
            einstellung: e.clone(),
            bpm: 120.0,
            verz: [
                GleitVerzoegerung::neu(max_s, sr, wechsel),
                GleitVerzoegerung::neu(max_s, sr, wechsel),
            ],
            fb_zustand: [0.0; 2],
            g_dry: Einpol::neu(1.0 - e.mix, 0.015, sr, 1e-5),
            g_wet: Einpol::neu(e.mix, 0.015, sr, 1e-5),
            g_feedback: Einpol::neu(e.feedback, 0.015, sr, 1e-5),
            g_mod_tiefe: Einpol::neu(e.mod_tiefe, 0.020, sr, 1e-5),
            g_diffusion: Einpol::neu(e.diffusion, 0.025, sr, 1e-5),
            g_freq_shift: Einpol::neu(e.freq_shift_hz, 0.020, sr, 1e-4),
            g_ducking: Einpol::neu(e.ducking, 0.020, sr, 1e-5),
            g_ausgang: Einpol::neu(db_zu_faktor(e.ausgang_db), 0.015, sr, 1e-5),
            g_freeze_in: Einpol::neu(if e.freeze { 0.0 } else { 1.0 }, 0.015, sr, 1e-5),
            fb_hp: [TptSvf::neu(e.hp_hz, 0.707, sr), TptSvf::neu(e.hp_hz, 0.707, sr)],
            fb_lp: [TptSvf::neu(e.lp_hz, 0.707, sr), TptSvf::neu(e.lp_hz, 0.707, sr)],
            tape: TapeStufe::neu(sr),
            bbd: BbdStufe::neu(sr),
            lofi: VintageDigitalStufe::neu(sr, VintageDigitalModus::LoFi),
            freq_shifter: HilbertFreqShifter::neu(sr),
            smear: [
                DiffusorKette4::neu(sr, [6.31, 9.77, 15.11, 22.43]),
                DiffusorKette4::neu(sr, [6.83, 10.33, 16.01, 23.81]),
            ],
            lfo: MehrphasenLfo::neu(0.0),
            fb_lim: FeedbackLimiter::neu(sr, 0.94),
            ducking: DuckingFolger::neu(sr),
            sample_zaehler: 0,
            koeff_schmutzig: true,
            hat_signal: false,
            stille_proben: 0,
        };
        d.ziele_aktualisieren();
        d.einrasten();
        d
    }

    fn wechsel_modus(w: DelayZeitWechsel) -> ZeitWechselModus {
        match w {
            DelayZeitWechsel::Band => ZeitWechselModus::BandRepitch,
            DelayZeitWechsel::Sanft => ZeitWechselModus::SanftCrossfade,
        }
    }

    #[inline]
    fn wet_schutz(x: f64) -> f64 {
        let ax = x.abs();
        if ax <= 1.0 {
            x
        } else {
            let rest = 0.32;
            (1.0 + rest * ((ax - 1.0) / rest).tanh()).copysign(x)
        }
    }

    /// Berechnet die Zielzeiten `(ms_l, ms_r)` aus Sync/Frei, Stereo-Modus, Groove/Feel, Shuffle & Spread.
    fn ziel_zeiten_ms(&self) -> (f64, f64) {
        let e = &self.einstellung;
        let base_l = if e.sync { e.note_l.ms_bei_bpm(self.bpm) } else { e.zeit_l_ms.clamp(1.0, 4000.0) };
        let base_r = if e.sync { e.note_r.ms_bei_bpm(self.bpm) } else { e.zeit_r_ms.clamp(1.0, 4000.0) };
        // Feel (Rush / Drag): verschiebt das Timing musikalisch um bis zu ±15 % vor/hinter das Raster
        let feel_fak = 1.0 + e.feel.clamp(-0.25, 0.25) * 0.60;
        let sh = e.shuffle.clamp(-0.5, 0.5);
        let sp = e.spread_ms.clamp(-35.0, 35.0);

        let (mut tl, mut tr) = match e.stereo_modus {
            DelayStereoModus::Gelinkt => {
                let t = base_l * feel_fak;
                (t - 0.5 * sp, t + 0.5 * sp)
            }
            DelayStereoModus::PingPong => {
                // Gesamter Hin-und-Rück-Zyklus (tl + tr = 2*t) bleibt taktsynchron, Shuffle versetzt den Rückschlag!
                let t = base_l * feel_fak;
                let swing = sh * 0.34;
                (t * (1.0 + swing) - 0.5 * sp, t * (1.0 - swing) + 0.5 * sp)
            }
            DelayStereoModus::Dual | DelayStereoModus::MidSide => {
                let tl0 = base_l * feel_fak;
                let tr0 = base_r * feel_fak * (1.0 + sh * 0.25);
                (tl0 - 0.5 * sp, tr0 + 0.5 * sp)
            }
        };
        tl = tl.clamp(1.0, 4000.0);
        tr = tr.clamp(1.0, 4000.0);
        (tl, tr)
    }

    fn ziele_aktualisieren(&mut self) {
        let e = &self.einstellung;
        let (dry, wet) = if e.nur_wet {
            (0.0, 1.0)
        } else {
            let m = e.mix.clamp(0.0, 1.0);
            ((1.0 - m).sqrt(), m.sqrt())
        };
        self.g_dry.ziel(dry);
        self.g_wet.ziel(wet);
        self.g_feedback.ziel(if e.freeze { 1.0 } else { e.feedback.clamp(0.0, 1.15) });
        self.g_mod_tiefe.ziel(e.mod_tiefe);
        self.g_diffusion.ziel(e.diffusion);
        self.g_freq_shift.ziel(e.freq_shift_hz);
        self.g_ducking.ziel(e.ducking);
        self.g_ausgang.ziel(db_zu_faktor(e.ausgang_db));
        self.g_freeze_in.ziel(if e.freeze { 0.0 } else { 1.0 });

        let wm = Self::wechsel_modus(e.zeit_wechsel);
        self.verz[0].modus_setzen(wm);
        self.verz[1].modus_setzen(wm);
        let (tl_ms, tr_ms) = self.ziel_zeiten_ms();
        self.verz[0].ziel_setzen(tl_ms * 0.001 * self.sr);
        self.verz[1].ziel_setzen(tr_ms * 0.001 * self.sr);
        self.koeff_schmutzig = true;
    }

    fn koeffizienten_anwenden(&mut self) {
        let e = &self.einstellung;
        // Resonanz sanft auf 0,707…3,8 abbilden (musikalische Dub-Resonanz ohne unkontrolliertes Pfeifen)
        let q = 0.707 + 3.1 * e.filter_reso.clamp(0.0, 0.85).powi(2);
        for ch in 0..2 {
            self.fb_hp[ch].setzen(e.hp_hz, q, self.sr);
            self.fb_lp[ch].setzen(e.lp_hz, q, self.sr);
        }
        self.koeff_schmutzig = false;
    }

    #[inline]
    fn rampe_ruht(&self) -> bool {
        !self.g_dry.laeuft()
            && !self.g_wet.laeuft()
            && !self.g_feedback.laeuft()
            && !self.g_mod_tiefe.laeuft()
            && !self.g_diffusion.laeuft()
            && !self.g_freq_shift.laeuft()
            && !self.g_ducking.laeuft()
            && !self.g_ausgang.laeuft()
            && !self.g_freeze_in.laeuft()
            && self.verz[0].ruht()
            && self.verz[1].ruht()
    }

    #[inline]
    fn stille_vorruecken(&mut self, anzahl: usize) {
        if anzahl == 0 {
            return;
        }
        self.sample_zaehler = self.sample_zaehler.wrapping_add(anzahl as u64);
        self.lfo.weiter_n(self.einstellung.mod_rate_hz, self.sr, anzahl);
        match self.einstellung.charakter {
            DelayCharakter::Tape => self.tape.vorruecken_stille(anzahl),
            DelayCharakter::VintageLoFi => self.lofi.vorruecken_stille(anzahl),
            DelayCharakter::FreqShift => self.freq_shifter.vorruecken_stille(anzahl, self.g_freq_shift.wert()),
            DelayCharakter::Digital | DelayCharakter::Analog => {}
        }
        self.verz[0].stille_vorruecken(anzahl);
        self.verz[1].stille_vorruecken(anzahl);
        self.smear[0].stille_vorruecken(anzahl);
        self.smear[1].stille_vorruecken(anzahl);
    }
}

impl Geraet for Delay {
    fn parameter(&mut self, id: u32, wert: f64) {
        let Some(b) = delay_param::bereich(id) else { return };
        let w = b.begrenzen(wert);
        self.einstellung.setzen(id, w);
        self.ziele_aktualisieren();
    }

    fn einrasten(&mut self) {
        self.g_dry.einrasten();
        self.g_wet.einrasten();
        self.g_feedback.einrasten();
        self.g_mod_tiefe.einrasten();
        self.g_diffusion.einrasten();
        self.g_freq_shift.einrasten();
        self.g_ducking.einrasten();
        self.g_ausgang.einrasten();
        self.g_freeze_in.einrasten();
        self.verz[0].einrasten();
        self.verz[1].einrasten();
        self.koeffizienten_anwenden();
    }

    fn transport(&mut self, bpm: f64, _spielt: bool, _schlag: f64) {
        if bpm.is_finite() && bpm >= 20.0 && (bpm - self.bpm).abs() > 1e-4 {
            self.bpm = bpm.clamp(20.0, 300.0);
            if self.einstellung.sync {
                let (tl_ms, tr_ms) = self.ziel_zeiten_ms();
                self.verz[0].ziel_setzen(tl_ms * 0.001 * self.sr);
                self.verz[1].ziel_setzen(tr_ms * 0.001 * self.sr);
            }
        }
    }

    fn prozess(&mut self, l: &mut [f32], r: &mut [f32], sidechain: Option<[&[f32]; 2]>, anzeige: &Anzeige) {
        let _schutz = denormal::Schutz::an();
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let sidechain = sidechain.filter(|[sl, sr_b]| sl.len() >= n && sr_b.len() >= n);
        let mut wet_max_l = 0.0f32;
        let mut wet_max_r = 0.0f32;
        let mut duck_max = 0.0f64;

        let mut start = 0usize;
        if !self.hat_signal && !self.einstellung.freeze && self.rampe_ruht() {
            if self.koeff_schmutzig {
                self.koeffizienten_anwenden();
            }
            match sidechain {
                Some([sl, sr_b]) => {
                    while start < n && l[start] == 0.0 && r[start] == 0.0 && sl[start] == 0.0 && sr_b[start] == 0.0 {
                        start += 1;
                    }
                }
                None => {
                    while start < n && l[start] == 0.0 && r[start] == 0.0 {
                        start += 1;
                    }
                }
            }
            if start > 0 {
                self.stille_vorruecken(start);
            }
            if start == n {
                let az = &anzeige.delay;
                az.zeit_ms[0].setzen((self.verz[0].aktuelle_verzoegerung() * 1000.0 / self.sr) as f32);
                az.zeit_ms[1].setzen((self.verz[1].aktuelle_verzoegerung() * 1000.0 / self.sr) as f32);
                az.ducking_db.setzen(0.0);
                az.aktiv.store(false, Ordering::Relaxed);
                return;
            }
            self.hat_signal = true;
            self.stille_proben = 0;
        }
        self.verz[0].markieren_unrein();
        self.verz[1].markieren_unrein();
        self.smear[0].markieren_unrein();
        self.smear[1].markieren_unrein();

        let mut i = start;
        while i < n {
            if self.koeff_schmutzig {
                self.koeffizienten_anwenden();
            }
            self.sample_zaehler = self.sample_zaehler.wrapping_add(1);

            let roh_l = l[i];
            let roh_r = r[i];
            let in_l = bereinigen(roh_l as f64);
            let in_r = bereinigen(roh_r as f64);
            let (sc_null, det_l, det_r) = match sidechain {
                Some([sl, sr_b]) => (sl[i] == 0.0 && sr_b[i] == 0.0, bereinigen(sl[i] as f64), bereinigen(sr_b[i] as f64)),
                None => (true, in_l, in_r),
            };

            let dry_g = self.g_dry.weiter();
            let wet_g = self.g_wet.weiter();
            let fb_g = self.g_feedback.weiter();
            let mod_t = self.g_mod_tiefe.weiter();
            let diff = self.g_diffusion.weiter();
            let shift_hz = self.g_freq_shift.weiter();
            let duck_amt = self.g_ducking.weiter();
            let out_g = self.g_ausgang.weiter();
            let freeze_in = self.g_freeze_in.weiter();

            // LFO + Tape-Wow/Flutter-Modulationsversatz in Samples
            self.lfo.weiter(self.einstellung.mod_rate_hz, self.sr);
            let lfo_q = self.lfo.quadratur();
            let (wow_l_ms, wow_r_ms) = if self.einstellung.charakter == DelayCharakter::Tape {
                self.tape.wow_flutter_ms(0.28 + 0.72 * mod_t)
            } else {
                (0.0, 0.0)
            };
            // Nutzer-Modulation: bis ±4,5 ms geschmeidige Quadratur-Modulation
            let lfo_ms_l = lfo_q.0 * mod_t * 4.5 + wow_l_ms;
            let lfo_ms_r = lfo_q.1 * mod_t * 4.5 + wow_r_ms;
            let mod_s_l = lfo_ms_l * 0.001 * self.sr;
            let mod_s_r = lfo_ms_r * 0.001 * self.sr;

            // 1. Eingang nach Stereo-Modus einspeisen
            let (write_l, write_r) = match self.einstellung.stereo_modus {
                DelayStereoModus::Gelinkt | DelayStereoModus::Dual => {
                    (in_l * freeze_in + self.fb_zustand[0], in_r * freeze_in + self.fb_zustand[1])
                }
                DelayStereoModus::PingPong => {
                    // Klassisches Ping-Pong: Mono-Summe startet auf Links, prallt nach Rechts und zurück
                    let mono_in = 0.5 * (in_l + in_r) * freeze_in;
                    (mono_in + self.fb_zustand[0], self.fb_zustand[1])
                }
                DelayStereoModus::MidSide => {
                    let mid = (in_l + in_r) * FRAC_1_SQRT_2 * freeze_in;
                    let side = (in_l - in_r) * FRAC_1_SQRT_2 * freeze_in;
                    (mid + self.fb_zustand[0], side + self.fb_zustand[1])
                }
            };

            // 2. Verzögerungsleitungen schreiben & lesen
            self.verz[0].schreiben(write_l);
            self.verz[1].schreiben(write_r);
            let tap_l = self.verz[0].lesen_und_weiter(mod_s_l);
            let tap_r = self.verz[1].lesen_und_weiter(mod_s_r);

            // 3. Charakter-Stufe im Feedback- & Echo-Weg (wird bei Freeze neutral gehalten, damit der
            //    eingefrorene Loop weder verdunkelt noch abdriftet)
            let (mut ch_l, mut ch_r) = if self.einstellung.freeze {
                (tap_l, tap_r)
            } else {
                match self.einstellung.charakter {
                    DelayCharakter::Digital => (tap_l, tap_r),
                    DelayCharakter::Tape => self.tape.schritt(tap_l, tap_r, 0.55),
                    DelayCharakter::Analog => self.bbd.schritt(tap_l, tap_r),
                    DelayCharakter::VintageLoFi => self.lofi.schritt(tap_l, tap_r),
                    DelayCharakter::FreqShift => {
                        // Hilbert-Einseitenband-Shift direkt am Tap: jedes Echo verschiebt um +Δf Hz!
                        self.freq_shifter.schritt(tap_l, tap_r, shift_hz, 0.0)
                    }
                }
            };

            // 4. Optionale Diffusion / Smear (aus `zeit_kern::DiffusorKette4`)
            if diff > 1e-4 {
                let d_g = (0.64 * diff, 0.56 * diff);
                let sm_l = self.smear[0].schritt(ch_l, d_g, 0.85, lfo_q, mod_t);
                let sm_r = self.smear[1].schritt(ch_r, d_g, 0.85, (-lfo_q.1, lfo_q.0), mod_t);
                ch_l += (sm_l - ch_l) * diff;
                ch_r += (sm_r - ch_r) * diff;
            }

            // 5. Resonantes HP/LP-Filter im Feedback-Weg (bei Freeze umgangen für stabilen Endlos-Loop)
            let (mut f_l, mut f_r) = (ch_l, ch_r);
            if !self.einstellung.freeze {
                if self.einstellung.hp_hz > 20.5 {
                    f_l = self.fb_hp[0].hochpass(f_l);
                    f_r = self.fb_hp[1].hochpass(f_r);
                }
                if self.einstellung.lp_hz < 19_900.0 {
                    f_l = self.fb_lp[0].tiefpass(f_l);
                    f_r = self.fb_lp[1].tiefpass(f_r);
                }
            }

            // 6. Feedback-Routing + Sicherheits-Limiter (115 % Selbstoszillation ohne Clipping/DC-Drift!)
            let (raw_fb_l, raw_fb_r) = match self.einstellung.stereo_modus {
                DelayStereoModus::PingPong => {
                    // Links füttert Rechts mit voller Energie (erster Ping-Pong-Rückschlag), Rechts füttert Links mit fb_g!
                    // Damit klingt Ping-Pong auch bei niedrigem Feedback als echtes L->R-Paar, und bei hohem FB
                    // balanciert sich die Kette L -> R -> L -> R sauber mit fb_g je Schritt!
                    let g_step = if self.einstellung.freeze { 1.0 } else { fb_g };
                    (f_r * g_step, f_l * g_step)
                }
                _ => (f_l * fb_g, f_r * fb_g),
            };
            let (lim_l, lim_r) = self.fb_lim.schritt(raw_fb_l, raw_fb_r);
            self.fb_zustand = [lim_l, lim_r];

            // 7. Wet-Ausgang nach Stereo-Modus (bei Mid-Side zurück nach L/R decodieren)
            let (mut wl, mut wr) = match self.einstellung.stereo_modus {
                DelayStereoModus::MidSide => (
                    (ch_l + ch_r) * FRAC_1_SQRT_2,
                    (ch_l - ch_r) * FRAC_1_SQRT_2,
                ),
                _ => (ch_l, ch_r),
            };

            // 8. Ducking & samtige Wet-Schutzdecke (100 % linear bis 1,0; fängt Phasendrehungs-Spitzen
            //    wie Hilbert-Allpass bei 115-%-Selbstoszillation sauber unter 1,32 ab)
            let duck_g = self.ducking.schritt(det_l, det_r, duck_amt);
            duck_max = duck_max.max(self.ducking.minderung_db());
            wl = Self::wet_schutz(wl * duck_g);
            wr = Self::wet_schutz(wr * duck_g);

            wet_max_l = wet_max_l.max((wl * wet_g).abs() as f32);
            wet_max_r = wet_max_r.max((wr * wet_g).abs() as f32);

            let yl = bereinigen((in_l * dry_g + wl * wet_g) * out_g);
            let yr = bereinigen((in_r * dry_g + wr * wet_g) * out_g);
            let out_l = yl as f32;
            let out_r = yr as f32;
            l[i] = out_l;
            r[i] = out_r;

            if roh_l == 0.0
                && roh_r == 0.0
                && !self.einstellung.freeze
                && fb_g < 0.995
                && sc_null
                && out_l == 0.0
                && out_r == 0.0
                && write_l.abs() < 1e-18
                && write_r.abs() < 1e-18
                && tap_l.abs() < 1e-18
                && tap_r.abs() < 1e-18
                && lim_l.abs() < 1e-18
                && lim_r.abs() < 1e-18
            {
                self.stille_proben = self.stille_proben.saturating_add(1);
                let cur_d = self.verz[0].aktuelle_verzoegerung().max(self.verz[1].aktuelle_verzoegerung());
                let smear_s = if diff > 1e-4 { 0.065 * self.sr } else { 0.0 };
                let schwelle = (cur_d + 0.008 * self.sr + smear_s).ceil() as u32 + 64;
                if self.stille_proben >= schwelle
                    && self.rampe_ruht()
                    && self.fb_hp[0].still()
                    && self.fb_hp[1].still()
                    && self.fb_lp[0].still()
                    && self.fb_lp[1].still()
                    && self.tape.still()
                    && self.bbd.still()
                    && self.lofi.still()
                    && self.freq_shifter.still()
                    && self.fb_lim.still()
                    && self.ducking.still()
                {
                    self.fb_zustand = [0.0; 2];
                    for ch in 0..2 {
                        self.fb_hp[ch].zuruecksetzen();
                        self.fb_lp[ch].zuruecksetzen();
                    }
                    self.tape.filter_leeren();
                    self.bbd.zuruecksetzen();
                    self.lofi.filter_leeren();
                    self.freq_shifter.filter_leeren();
                    self.fb_lim.zuruecksetzen();
                    self.ducking.zuruecksetzen();
                    self.hat_signal = false;
                    self.stille_proben = 0;
                    let mut j = i + 1;
                    match sidechain {
                        Some([sl, sr_b]) => {
                            while j < n && l[j] == 0.0 && r[j] == 0.0 && sl[j] == 0.0 && sr_b[j] == 0.0 {
                                j += 1;
                            }
                        }
                        None => {
                            while j < n && l[j] == 0.0 && r[j] == 0.0 {
                                j += 1;
                            }
                        }
                    }
                    let uebersprungen = j - (i + 1);
                    if uebersprungen > 0 {
                        self.stille_vorruecken(uebersprungen);
                    }
                    if j == n {
                        break;
                    }
                    self.hat_signal = true;
                    self.verz[0].markieren_unrein();
                    self.verz[1].markieren_unrein();
                    self.smear[0].markieren_unrein();
                    self.smear[1].markieren_unrein();
                    i = j;
                    continue;
                }
            } else {
                self.stille_proben = 0;
            }
            i += 1;
        }

        let az = &anzeige.delay;
        az.wet_spitze[0].anheben(wet_max_l);
        az.wet_spitze[1].anheben(wet_max_r);
        az.zeit_ms[0].setzen((self.verz[0].aktuelle_verzoegerung() * 1000.0 / self.sr) as f32);
        az.zeit_ms[1].setzen((self.verz[1].aktuelle_verzoegerung() * 1000.0 / self.sr) as f32);
        az.ducking_db.setzen(duck_max as f32);
        az.aktiv.store(wet_max_l > 1e-4 || wet_max_r > 1e-4, Ordering::Relaxed);
    }

    fn zuruecksetzen(&mut self) {
        self.verz[0].zuruecksetzen();
        self.verz[1].zuruecksetzen();
        self.fb_zustand = [0.0; 2];
        for i in 0..2 {
            self.fb_hp[i].zuruecksetzen();
            self.fb_lp[i].zuruecksetzen();
            self.smear[i].zuruecksetzen();
        }
        self.tape.zuruecksetzen();
        self.bbd.zuruecksetzen();
        self.lofi.zuruecksetzen();
        self.freq_shifter.zuruecksetzen();
        self.lfo.zuruecksetzen(0.0);
        self.fb_lim.zuruecksetzen();
        self.ducking.zuruecksetzen();
        self.sample_zaehler = 0;
        self.koeff_schmutzig = true;
        self.hat_signal = false;
        self.stille_proben = 0;
    }
}
