//! OSYNTH Raumhall (OSY-124): Flaggschiff-Reverb mit 5 physikalisch eigenständigen Topologien
//! auf Basis von [`crate::zeit_kern`]:
//!
//! 1. **Konzertsaal:** 16-Kanal Hadamard-FDN (`H₁₆/4`) mit 4-fach moduliertem Eingangs-Diffusor,
//!    teilerfremden modulierten Längen und proportionaler 2-Band-T60-Dämpfung (Jot 1991).
//! 2. **Plattenhall:** Hochdichte Dattorro-Figure-8-Platte (JAES 1997) + 4-fach Eingangs-Allpass-
//!    Diffusor + 7-Abgriff-Stereo-Matrix (Vorbild EMT 140 / VintageVerb Plate).
//! 3. **Raum:** 12-Tap Stereo-Early-Reflections-Engine + straffes 8-Kanal-Hadamard-FDN (`H₈/√8`).
//! 4. **Federhall:** Gestimmte Allpass-Dispersionsketten (24.-Ordnung Eingang + 12.-Ordnung je
//!    Feder-Durchlauf) + 2 orthogonal gekoppelte Feder-Tanks mit sanfter Feder-Sättigung.
//! 5. **Shimmer:** 16-Kanal Hadamard-FDN mit Dual-Window-Hann-Pitch-Shifter (+12 / +7 / −12 / Akkord)
//!    und samtigem Höhen-Tiefpass im Feedback-Pfad.
//!
//! ## Echtzeit-Vertrag
//! Reserviert Speicher ausschließlich in [`Reverb::neu`]; [`Geraet::prozess`] ist streng
//! allokationsfrei (`assert_no_alloc`), 64-Bit-intern, blockgrößen-invariant (inkl. Blockgröße 1),
//! denormalgeschützt und selbstheilend gegen `NaN`/`Inf`.
use crate::bausteine::denormal;
use crate::bausteine::glaettung::{Einpol, db_zu_faktor};
use crate::zeit_kern::verzoegerung::bereinigen;
use crate::zeit_kern::{
    Allpass1, AsymTanh, DaempfungsFilter, DaempfungsSatz, DcBlocker, DiffusorKette4,
    DispersionsKette, DualWindowPitchShifter, DuckingFolger, EinpolHochpass, EinpolTiefpass,
    FeedbackLimiter, GleitVerzoegerung, MehrphasenLfo, TptSvf, Verzoegerung,
    VintageDigitalModus, VintageDigitalStufe, ZeitWechselModus, asymmetrisch_tanh, hadamard_8,
    hadamard_16,
};
use crate::{Anzeige, AtomF32, Geraet};
use osynth_modell::reverb::{
    ReverbAera, ReverbEinstellung, ReverbModus, ReverbShimmerIntervall, reverb_param,
};
use std::sync::atomic::{AtomicBool, Ordering};

/// Anzeige-Daten von Raumhall für die Oberfläche (Audio-Thread schreibt, UI liest lockfrei).
pub struct ReverbAnzeige {
    /// Wet-Signalspitze links/rechts seit dem letzten Lesen (`tauschen(0.0)`)
    pub wet_spitze: [AtomF32; 2],
    /// Aktuelle Ducking-Pegelminderung in dB (≥ 0)
    pub ducking_db: AtomF32,
    /// Läuft gerade hörbares Hallsignal (für 0-Hz-Idle bei Stille)
    pub aktiv: AtomicBool,
}

impl ReverbAnzeige {
    pub fn neu() -> Self {
        ReverbAnzeige {
            wet_spitze: [AtomF32::neu(0.0), AtomF32::neu(0.0)],
            ducking_db: AtomF32::neu(0.0),
            aktiv: AtomicBool::new(false),
        }
    }
}

/// 16 teilerfremd/inkommensurabel gestaffelte Grundzeiten (ms) für das 16-Kanal-Konzertsaal-FDN.
/// Summe ≈ 625 ms: sehr rascher, samtiger Dichteaufbau ab 50 ms und hohe Modendichte ohne Metallik.
const HALL_ZEITEN_MS: [f64; 16] = [
    18.73, 20.53, 22.43, 24.47, 26.71, 29.17, 31.81, 34.67,
    37.93, 41.29, 44.83, 48.71, 52.97, 57.43, 62.17, 71.29,
];

/// 8 straffe Grundzeiten (ms) für das 8-Kanal-Raum-FDN.
const RAUM_ZEITEN_MS: [f64; 8] = [11.53, 14.27, 17.41, 21.11, 25.31, 29.99, 35.17, 41.29];

/// 12 physikalische Early-Reflection-Zeiten (ms), Azimut-Gewichte (L, R) und Vorzeichen für `Raum`.
const RAUM_ER_TAPS: [(f64, f64, f64); 12] = [
    (3.7, 0.85, 0.25),
    (6.2, -0.30, 0.82),
    (9.1, 0.72, -0.42),
    (12.8, -0.45, -0.68),
    (16.4, 0.64, 0.35),
    (20.9, -0.32, 0.60),
    (25.3, -0.54, 0.38),
    (30.1, 0.44, -0.50),
    (34.8, 0.48, 0.24),
    (39.2, -0.26, -0.44),
    (44.1, 0.38, -0.30),
    (49.6, -0.32, 0.36),
];

/// Dattorro-Figure-8-Platte: originale Verhältnisse bei 29,761 kHz, skaliert mit Faktor 0,48 plus
/// 6-stufige Eingangs-Allpass-Diffusion für blitzschnelle, seidenweiche EMT-140-Plattendichte.
const PLATTE_SKALA: f64 = 0.48;
const PLATTE_IN_AP_MS: [f64; 6] = [4.77, 3.60, 12.73, 9.31, 14.83, 18.47];
const PLATTE_AP1_MS: [f64; 2] = [22.58 * PLATTE_SKALA, 30.51 * PLATTE_SKALA];
const PLATTE_D1_MS: [f64; 2] = [149.63 * PLATTE_SKALA, 141.70 * PLATTE_SKALA];
const PLATTE_AP2_MS: [f64; 2] = [60.48 * PLATTE_SKALA, 89.24 * PLATTE_SKALA];
const PLATTE_D2_MS: [f64; 2] = [125.00 * PLATTE_SKALA, 106.28 * PLATTE_SKALA];

/// Federhall: 2 gekoppelte Schraubenfedern (leicht versetzte Längen wie Accutronics Typ 4/8).
const FEDER_ZEITEN_MS: [f64; 2] = [37.43, 49.71];

/// Intervall (Samples), in dem Filterkoeffizienten aktualisiert werden (samplebasiert -> blockgrößen-invariant!).
const KOEFF_TAKT: u64 = 32;

/// Universelle 12-Tap Stereo-Early-Reflections-Engine (Dragonfly-Architektur):
/// in allen 5 Hall-Topologien nutzbar, mit `Größe` stufenlos skaliert, direkt am Ausgang
/// (`Early Level`) und wahlweise als Vorstufe in den Late-Hall-Tank (`Early Send`) mischbar.
/// Vorberechnete ER-Taps `(ms, gl_dist, gl_cross_dist, gr_dist, gr_cross_dist)` ohne Division je Sample.
struct FruehReflexionen {
    puffer: [Verzoegerung; 2],
    lp: [EinpolTiefpass; 2],
    hp: [EinpolHochpass; 2],
    taps: [(f64, f64, f64, f64, f64); 12],
    sr: f64,
}

/// Energie-Normierung der 12 Early-Reflection-Taps auf konsistenten Arbeitspegel (≈ 0 dB RMS
/// für ein unkorreliertes/breitbandiges Signal bei `Early Level = 100 %`).
const ER_EINHEITS_SKALA: f64 = 0.76;

impl FruehReflexionen {
    fn neu(sr: f64) -> Self {
        let er_max = (0.120 * sr).ceil() as usize;
        let taps = RAUM_ER_TAPS.map(|(ms, gl, gr)| {
            let dist = 1.0 / (1.0 + 0.025 * ms);
            (ms, gl * dist, gl * 0.25 * dist, gr * dist, gr * 0.25 * dist)
        });
        FruehReflexionen {
            puffer: [Verzoegerung::neu(er_max), Verzoegerung::neu(er_max)],
            lp: [EinpolTiefpass::neu(9500.0, sr), EinpolTiefpass::neu(9500.0, sr)],
            hp: [EinpolHochpass::neu(65.0, sr), EinpolHochpass::neu(65.0, sr)],
            taps,
            sr,
        }
    }

    fn koeffizienten_setzen(&mut self, daempfung_hz: f64) {
        let cut = daempfung_hz.clamp(1600.0, 16_000.0);
        self.lp[0].setzen(cut, self.sr);
        self.lp[1].setzen(cut, self.sr);
    }

    #[inline]
    fn nur_schreiben(&mut self, in_l: f64, in_r: f64) {
        self.puffer[0].schreiben(in_l);
        self.puffer[1].schreiben(in_r);
    }

    #[inline]
    fn schritt(&mut self, in_l: f64, in_r: f64, groesse: f64) -> (f64, f64) {
        self.puffer[0].schreiben(in_l);
        self.puffer[1].schreiben(in_r);

        let mut er_l = 0.0;
        let mut er_r = 0.0;
        let er_sk = groesse.clamp(0.35, 1.8);
        let ms_zu_samp = er_sk * 0.001 * self.sr;
        for &(ms, gl, gl_x, gr, gr_x) in &self.taps {
            let d = (ms * ms_zu_samp).max(2.0);
            let sl = self.puffer[0].lesen_linear(d);
            let sr_v = self.puffer[1].lesen_linear(d);
            er_l += sl * gl + sr_v * gl_x;
            er_r += sr_v * gr + sl * gr_x;
        }
        let ol = self.hp[0].schritt(self.lp[0].schritt(er_l * ER_EINHEITS_SKALA));
        let or = self.hp[1].schritt(self.lp[1].schritt(er_r * ER_EINHEITS_SKALA));
        (ol, or)
    }

    fn zuruecksetzen(&mut self) {
        for i in 0..2 {
            self.puffer[i].zuruecksetzen();
            self.lp[i].zuruecksetzen();
            self.hp[i].zuruecksetzen();
        }
    }
}

/// 16-Kanal Hadamard-FDN (gemeinsam genutzt von `Konzertsaal` und `Shimmer`).
struct HallFdn16 {
    diff_l: DiffusorKette4,
    diff_r: DiffusorKette4,
    leitungen: [Verzoegerung; 16],
    daempfung: [DaempfungsFilter; 16],
    dc: [DcBlocker; 16],
    basis_samples: [f64; 16],
    mod_hub: [f64; 16],
    drift_tab: [[(f64, f64); 3]; 16],
    rueck: [f64; 16],
    freeze_lim: FeedbackLimiter,
    // Shimmer-Zusatzstufe (nur im Modus `Shimmer` aktiv)
    shimmer_ps: DualWindowPitchShifter,
    shimmer_lp: [EinpolTiefpass; 2],
    shimmer_hp: [EinpolHochpass; 2],
}

impl HallFdn16 {
    fn neu(sr: f64) -> Self {
        let basis_samples = HALL_ZEITEN_MS.map(|ms| (ms * 0.001 * sr).max(16.0));
        let max_mod = (0.0048 * sr).ceil() as usize;
        let leitungen = std::array::from_fn(|i| {
            let max_s = (basis_samples[i] * 2.05).ceil() as usize + max_mod + 16;
            Verzoegerung::neu(max_s)
        });
        // Individuelle sanfte Modulationshübe je Leitung (0,4…1,3 ms) für schwebende Dichte ohne Verstimmung
        let mod_hub = std::array::from_fn(|i| {
            let ms = 0.45 + 0.85 * ((i as f64 + 0.5) / 16.0);
            let vorz = if i % 2 == 0 { 1.0 } else { -1.0 };
            ms * 0.001 * sr * vorz
        });
        HallFdn16 {
            diff_l: DiffusorKette4::neu(sr, [4.77, 3.60, 12.73, 9.31]),
            diff_r: DiffusorKette4::neu(sr, [5.19, 3.93, 13.47, 9.89]),
            leitungen,
            daempfung: [DaempfungsFilter::neu(); 16],
            dc: [DcBlocker::neu(sr); 16],
            basis_samples,
            mod_hub,
            drift_tab: MehrphasenLfo::drift_tabelle::<16>(),
            rueck: [0.0; 16],
            freeze_lim: FeedbackLimiter::neu(sr, 1.05),
            shimmer_ps: DualWindowPitchShifter::neu(sr),
            shimmer_lp: [EinpolTiefpass::neu(6500.0, sr), EinpolTiefpass::neu(6500.0, sr)],
            shimmer_hp: [EinpolHochpass::neu(120.0, sr), EinpolHochpass::neu(120.0, sr)],
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn koeffizienten_setzen(
        &mut self,
        groesse: f64,
        decay_s: f64,
        bass_mult: f64,
        uebergang_hz: f64,
        daempfung_hz: f64,
        freeze: bool,
        sr: f64,
    ) {
        let sk = groesse.clamp(0.25, 2.0);
        let satz = DaempfungsSatz::neu(decay_s, bass_mult, uebergang_hz, daempfung_hz, freeze, sr);
        let sk_durch_sr = sk / sr;
        for i in 0..16 {
            self.daempfung[i].konfigurieren_mit(self.basis_samples[i] * sk_durch_sr, &satz);
        }
        let shim_cut = daempfung_hz.min(7200.0).max(1200.0);
        self.shimmer_lp[0].setzen(shim_cut, sr);
        self.shimmer_lp[1].setzen(shim_cut, sr);
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    fn schritt(
        &mut self,
        in_l: f64,
        in_r: f64,
        groesse: f64,
        diffusion: f64,
        mod_tiefe: f64,
        lfo: &MehrphasenLfo,
        tank_drive: f64,
        freeze_aktiv: bool,
        shimmer_modus: bool,
        shimmer_anteil: f64,
        shimmer_intervall: ReverbShimmerIntervall,
    ) -> (f64, f64) {
        let sk = groesse.clamp(0.25, 2.0);
        let lfo_q = lfo.quadratur();
        let diff_g = (diffusion * 0.72, diffusion * 0.64);
        let diff_mod = mod_tiefe.clamp(0.0, 1.0);
        let dl = self.diff_l.schritt(in_l, diff_g, sk.clamp(0.5, 1.5), lfo_q, diff_mod);
        let dr = self.diff_r.schritt(in_r, diff_g, sk.clamp(0.5, 1.5), (-lfo_q.1, lfo_q.0), diff_mod);

        // 1. Alle 16 Leitungen moduliert auslesen (3 `sin_cos()` statt 48 `sin()` + 48 `rem_euclid()`)
        let mut gelesen = [0.0; 16];
        let mt = mod_tiefe.clamp(0.0, 2.0);
        if mt > 1e-6 {
            let basis = lfo.drift_basis();
            for i in 0..16 {
                let m = MehrphasenLfo::drift_aus_basis(&basis, &self.drift_tab[i]) * self.mod_hub[i] * mt;
                let d = (self.basis_samples[i] * sk + m).max(2.0);
                gelesen[i] = self.leitungen[i].lesen_hermite(d);
            }
        } else {
            for i in 0..16 {
                let d = (self.basis_samples[i] * sk).max(2.0);
                gelesen[i] = self.leitungen[i].lesen_hermite(d);
            }
        }

        // 2. Orthogonaler Stereo-Ausgang aus allen 16 Kanälen (L/R unkorreliert, energienormiert)
        let mut out_l = 0.0;
        let mut out_r = 0.0;
        for (i, &v) in gelesen.iter().enumerate() {
            let s_l = if (i & 1) == 0 { 1.0 } else { -1.0 };
            let s_r = if ((i >> 1) & 1) == 0 { 1.0 } else { -1.0 };
            if (i & 1) == 0 {
                out_l += v * s_r;
                out_r += v * s_l * 0.35;
            } else {
                out_r += v * s_r;
                out_l += v * s_l * 0.35;
            }
        }
        // Energienormierung (√(8 + 8*0,35²) ≈ 3,0; 1/3 ≈ 0,333 -> normierter RMS je Stereo-Kanal)
        out_l *= 0.33;
        out_r *= 0.33;

        // 3. Hadamard-Rückkopplungsmatrix (exakt unitär)
        let mut gemischt = gelesen;
        hadamard_16(&mut gemischt);

        // 4. Optionale Shimmer-Pitch-Shift-Rückkopplung im Tank (exakt energieerhaltende Mischung!)
        let (shim_l, shim_r, fdn_skala) = if shimmer_modus && shimmer_anteil > 1e-4 {
            let (ps_l, ps_r) = match shimmer_intervall {
                ReverbShimmerIntervall::OktaveHoch => self.shimmer_ps.schritt(out_l, out_r, 12.0),
                ReverbShimmerIntervall::QuinteHoch => self.shimmer_ps.schritt(out_l, out_r, 7.0),
                ReverbShimmerIntervall::OktaveTief => self.shimmer_ps.schritt(out_l, out_r, -12.0),
                ReverbShimmerIntervall::Akkord => self.shimmer_ps.schritt_zweiklang(out_l, out_r, 12.0, 7.0, 0.42),
            };
            let fl = self.shimmer_lp[0].schritt(self.shimmer_hp[0].schritt(ps_l));
            let fr = self.shimmer_lp[1].schritt(self.shimmer_hp[1].schritt(ps_r));
            // Energieerhaltende Aufteilung je Leitung: keep² + s² = 1 (die 16 teilerfremden
            // Verzögerungslängen dekorrelieren die Einspeisung vor dem nächsten Hadamard-Durchlauf!)
            let s = shimmer_anteil.clamp(0.0, 1.0) * 0.52;
            let keep = (1.0 - s * s).max(0.55).sqrt();
            (fl * s, fr * s, keep)
        } else {
            (0.0, 0.0, 1.0)
        };

        // 5. Dämpfung, DC-Blocker, Injektion und Zurückschreiben
        let sat = if tank_drive > 1e-4 { Some(AsymTanh::neu(tank_drive, 0.03)) } else { None };
        let inj_in_l = (dl * 0.85 + dr * 0.15) * 0.36;
        let inj_in_r = (dr * 0.85 + dl * 0.15) * 0.36;
        for i in 0..16 {
            let vorz = if ((i >> 2) & 1) == 0 { 1.0 } else { -1.0 };
            let shim_fb = if (i & 1) == 0 { shim_l * vorz } else { shim_r * vorz };
            let mut y = self.daempfung[i].schritt(gemischt[i] * fdn_skala + shim_fb);
            if let Some(s) = sat {
                y = s.schritt(y);
            }
            y = self.dc[i].schritt(y);
            let inj = if (i & 1) == 0 { inj_in_l * vorz } else { inj_in_r * vorz };
            let neu = y + inj;
            self.rueck[i] = if freeze_aktiv {
                neu.clamp(-1.8, 1.8)
            } else {
                neu
            };
            self.leitungen[i].schreiben(self.rueck[i]);
        }

        // Feine Ausgangs-Pegelanpassung (konsistent zu Plate/Room)
        let out_l = out_l * 0.80;
        let out_r = out_r * 0.80;

        if freeze_aktiv {
            let (fl, fr) = self.freeze_lim.schritt(out_l, out_r);
            (fl, fr)
        } else {
            (out_l, out_r)
        }
    }

    fn vorruecken_stille(&mut self, n: usize, shimmer_intervall: ReverbShimmerIntervall, shimmer_anteil: f64) {
        if shimmer_anteil > 1e-4 {
            match shimmer_intervall {
                ReverbShimmerIntervall::OktaveHoch => self.shimmer_ps.vorruecken_stille(n, 12.0, None),
                ReverbShimmerIntervall::QuinteHoch => self.shimmer_ps.vorruecken_stille(n, 7.0, None),
                ReverbShimmerIntervall::OktaveTief => self.shimmer_ps.vorruecken_stille(n, -12.0, None),
                ReverbShimmerIntervall::Akkord => self.shimmer_ps.vorruecken_stille(n, 12.0, Some(7.0)),
            }
        }
    }

    fn zuruecksetzen(&mut self) {
        self.diff_l.zuruecksetzen();
        self.diff_r.zuruecksetzen();
        for i in 0..16 {
            self.leitungen[i].zuruecksetzen();
            self.daempfung[i].zuruecksetzen();
            self.dc[i].zuruecksetzen();
            self.rueck[i] = 0.0;
        }
        self.freeze_lim.zuruecksetzen();
        self.shimmer_ps.zuruecksetzen();
        self.shimmer_lp[0].zuruecksetzen();
        self.shimmer_lp[1].zuruecksetzen();
        self.shimmer_hp[0].zuruecksetzen();
        self.shimmer_hp[1].zuruecksetzen();
    }
}

/// Dattorro-Figure-8-Plattenhall (Vorbild EMT 140 / VintageVerb Plate).
struct PlatteDattorro {
    in_bw: EinpolTiefpass,
    in_ap: [Allpass1; 6],
    in_ap_basis: [f64; 6],
    // Zwei gekoppelte Figure-8-Hälften (0 = links/A, 1 = rechts/B)
    ap1: [Allpass1; 2],
    d1: [Verzoegerung; 2],
    damp: [DaempfungsFilter; 2],
    dc: [DcBlocker; 2],
    ap2: [Allpass1; 2],
    d2: [Verzoegerung; 2],
    ap1_basis: [f64; 2],
    d1_basis: [f64; 2],
    ap2_basis: [f64; 2],
    d2_basis: [f64; 2],
    mod_hub: f64,
    kreuz: [f64; 2],
    freeze_lim: FeedbackLimiter,
    sr: f64,
    /// Vorberechnete Tap-Längen zu `cache_sk` (spart 26 `.round() as usize` je Sample)
    cache_sk: f64,
    in_ap_len: [usize; 6],
    d1_len: [usize; 2],
    ap2_len: [usize; 2],
    d2_len: [usize; 2],
    taps_l: [usize; 7],
    taps_r: [usize; 7],
}

impl PlatteDattorro {
    fn neu(sr: f64) -> Self {
        let in_ap_basis = PLATTE_IN_AP_MS.map(|ms| (ms * 0.001 * sr).max(4.0));
        let ap1_basis = PLATTE_AP1_MS.map(|ms| (ms * 0.001 * sr).max(8.0));
        let d1_basis = PLATTE_D1_MS.map(|ms| (ms * 0.001 * sr).max(16.0));
        let ap2_basis = PLATTE_AP2_MS.map(|ms| (ms * 0.001 * sr).max(12.0));
        let d2_basis = PLATTE_D2_MS.map(|ms| (ms * 0.001 * sr).max(16.0));
        let max_mod = (0.0036 * sr).ceil() as usize;

        PlatteDattorro {
            in_bw: EinpolTiefpass::neu(14_500.0, sr),
            in_ap: std::array::from_fn(|i| Allpass1::neu((in_ap_basis[i] * 2.1).ceil() as usize + 16)),
            in_ap_basis,
            ap1: std::array::from_fn(|i| Allpass1::neu((ap1_basis[i] * 2.1).ceil() as usize + max_mod + 16)),
            d1: std::array::from_fn(|i| Verzoegerung::neu((d1_basis[i] * 2.1).ceil() as usize + 16)),
            damp: [DaempfungsFilter::neu(); 2],
            dc: [DcBlocker::neu(sr); 2],
            ap2: std::array::from_fn(|i| Allpass1::neu((ap2_basis[i] * 2.1).ceil() as usize + 16)),
            d2: std::array::from_fn(|i| Verzoegerung::neu((d2_basis[i] * 2.1).ceil() as usize + 16)),
            ap1_basis,
            d1_basis,
            ap2_basis,
            d2_basis,
            mod_hub: 0.00075 * sr,
            kreuz: [0.0; 2],
            freeze_lim: FeedbackLimiter::neu(sr, 1.05),
            sr,
            cache_sk: f64::NAN,
            in_ap_len: [2; 6],
            d1_len: [4; 2],
            ap2_len: [4; 2],
            d2_len: [4; 2],
            taps_l: [2; 7],
            taps_r: [2; 7],
        }
    }

    #[inline]
    fn taps_aktualisieren(&mut self, sk: f64) {
        if sk == self.cache_sk {
            return;
        }
        self.cache_sk = sk;
        let sk_in = sk.clamp(0.4, 1.6);
        for i in 0..6 {
            self.in_ap_len[i] = (self.in_ap_basis[i] * sk_in).round().max(2.0) as usize;
        }
        for h in 0..2 {
            self.d1_len[h] = (self.d1_basis[h] * sk).round().max(4.0) as usize;
            self.ap2_len[h] = (self.ap2_basis[h] * sk).round().max(4.0) as usize;
            self.d2_len[h] = (self.d2_basis[h] * sk).round().max(4.0) as usize;
        }
        let tap = |basis: f64, frac: f64| -> usize { ((basis * sk * frac).round() as usize).max(2) };
        self.taps_l = [
            tap(self.d1_basis[1], 0.063),
            tap(self.d1_basis[1], 0.705),
            tap(self.ap2_basis[1], 0.720),
            tap(self.d2_basis[1], 0.631),
            tap(self.d1_basis[0], 0.447),
            tap(self.ap2_basis[0], 0.104),
            tap(self.d2_basis[0], 0.503),
        ];
        self.taps_r = [
            tap(self.d1_basis[0], 0.079),
            tap(self.d1_basis[0], 0.815),
            tap(self.ap2_basis[0], 0.682),
            tap(self.d2_basis[0], 0.719),
            tap(self.d1_basis[1], 0.501),
            tap(self.ap2_basis[1], 0.126),
            tap(self.d2_basis[1], 0.038),
        ];
    }

    #[allow(clippy::too_many_arguments)]
    fn koeffizienten_setzen(
        &mut self,
        groesse: f64,
        decay_s: f64,
        bass_mult: f64,
        uebergang_hz: f64,
        daempfung_hz: f64,
        freeze: bool,
    ) {
        let sk = groesse.clamp(0.25, 2.0);
        for h in 0..2 {
            // Mittlere Gruppenlaufzeit einer Figure-8-Hälfte: Summe aller 4 Stufen in dieser Hälfte
            let tau_s = (self.ap1_basis[h] + self.d1_basis[h] + self.ap2_basis[h] + self.d2_basis[h]) * sk / self.sr;
            self.damp[h].konfigurieren(tau_s, decay_s, bass_mult, uebergang_hz, daempfung_hz, freeze, self.sr);
        }
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    fn schritt(
        &mut self,
        in_l: f64,
        in_r: f64,
        groesse: f64,
        diffusion: f64,
        mod_tiefe: f64,
        lfo: &MehrphasenLfo,
        tank_drive: f64,
        freeze_aktiv: bool,
    ) -> (f64, f64) {
        let sk = groesse.clamp(0.25, 2.0);
        self.taps_aktualisieren(sk);
        let diff_eff = (0.45 + 0.55 * diffusion.clamp(0.0, 1.0)).clamp(0.25, 1.0);
        // Eingangs-Summe (wie EMT 140 Stahlplatten-Treiber) + 6-fach Allpass-Diffusion
        let mono_in = 0.5 * (in_l + in_r);
        let diff_bw = self.in_bw.schritt(mono_in);
        let in_gs = [
            0.75 * diff_eff,
            0.75 * diff_eff,
            0.65 * diff_eff,
            0.65 * diff_eff,
            0.62 * diff_eff,
            0.58 * diff_eff,
        ];
        let mut x = diff_bw;
        for i in 0..6 {
            x = self.in_ap[i].schritt(x, self.in_ap_len[i], in_gs[i]);
        }
        // Leichte Stereo-Asymmetrie in der Einspeisung bewahrt Stereopanning der Quelle
        let diff_stereo = 0.25 * (in_l - in_r);
        let inj = [x + diff_stereo, x - diff_stereo];

        let (sin_m, cos_m) = lfo.quadratur();
        let mt = mod_tiefe.clamp(0.0, 2.0);
        let mods = [sin_m * self.mod_hub * mt, cos_m * self.mod_hub * mt];
        let ap1_g = -0.72 * diff_eff;
        let ap2_g = 0.58 * diff_eff;
        let sat = if tank_drive > 1e-4 { Some(AsymTanh::neu(tank_drive, 0.03)) } else { None };

        let mut neu_kreuz = [0.0; 2];
        for h in 0..2 {
            // Figure-8-Kreuzkopplung: Hälfte 0 erhält Rücklauf aus Hälfte 1 und umgekehrt
            let ein = inj[h] + self.kreuz[1 - h];
            let a1_d = (self.ap1_basis[h] * sk + mods[h]).max(2.0);
            let s1 = self.ap1[h].schritt_moduliert(ein, a1_d, ap1_g);
            self.d1[h].schreiben(s1);
            let s2 = self.d1[h].lesen_ganz(self.d1_len[h]);
            let mut s3 = self.damp[h].schritt(s2);
            if let Some(st) = sat {
                s3 = st.schritt(s3);
            }
            s3 = self.dc[h].schritt(s3);
            let s4 = self.ap2[h].schritt(s3, self.ap2_len[h], ap2_g);
            self.d2[h].schreiben(s4);
            let aus = self.d2[h].lesen_ganz(self.d2_len[h]);
            neu_kreuz[h] = if freeze_aktiv { aus.clamp(-1.8, 1.8) } else { aus };
        }
        self.kreuz = neu_kreuz;

        // 7-Tap Stereo-Ausgangsmatrix nach Dattorro (JAES 1997), proportional zu `sk`:
        let tl = &self.taps_l;
        let tr = &self.taps_r;
        let l = self.d1[1].lesen_ganz(tl[0])
            + self.d1[1].lesen_ganz(tl[1])
            - self.ap2[1].abgriff(tl[2])
            + self.d2[1].lesen_ganz(tl[3])
            - self.d1[0].lesen_ganz(tl[4])
            - self.ap2[0].abgriff(tl[5])
            - self.d2[0].lesen_ganz(tl[6]);

        let r = self.d1[0].lesen_ganz(tr[0])
            + self.d1[0].lesen_ganz(tr[1])
            - self.ap2[0].abgriff(tr[2])
            + self.d2[0].lesen_ganz(tr[3])
            - self.d1[1].lesen_ganz(tr[4])
            - self.ap2[1].abgriff(tr[5])
            - self.d2[1].lesen_ganz(tr[6]);

        let out_l = l * 0.34;
        let out_r = r * 0.34;
        if freeze_aktiv {
            self.freeze_lim.schritt(out_l, out_r)
        } else {
            (out_l, out_r)
        }
    }

    fn zuruecksetzen(&mut self) {
        self.in_bw.zuruecksetzen();
        for a in &mut self.in_ap {
            a.zuruecksetzen();
        }
        for h in 0..2 {
            self.ap1[h].zuruecksetzen();
            self.d1[h].zuruecksetzen();
            self.damp[h].zuruecksetzen();
            self.dc[h].zuruecksetzen();
            self.ap2[h].zuruecksetzen();
            self.d2[h].zuruecksetzen();
        }
        self.kreuz = [0.0; 2];
        self.freeze_lim.zuruecksetzen();
    }
}

/// Realistischer Raum: straffes 8-Kanal-Hadamard-FDN (`H₈/√8`, gespeist aus Pre-Delay + `Early Send`).
struct RaumEngine {
    diff: [Allpass1; 2],
    diff_basis: [f64; 2],
    leitungen: [Verzoegerung; 8],
    daempfung: [DaempfungsFilter; 8],
    dc: [DcBlocker; 8],
    basis_samples: [f64; 8],
    mod_hub: [f64; 8],
    drift_tab: [[(f64, f64); 3]; 8],
    freeze_lim: FeedbackLimiter,
    sr: f64,
}

impl RaumEngine {
    fn neu(sr: f64) -> Self {
        let diff_basis = [3.11 * 0.001 * sr, 4.43 * 0.001 * sr];
        let basis_samples = RAUM_ZEITEN_MS.map(|ms| (ms * 0.001 * sr).max(12.0));
        let max_mod = (0.0028 * sr).ceil() as usize;
        RaumEngine {
            diff: [
                Allpass1::neu((diff_basis[0] * 2.1).ceil() as usize + 16),
                Allpass1::neu((diff_basis[1] * 2.1).ceil() as usize + 16),
            ],
            diff_basis,
            leitungen: std::array::from_fn(|i| Verzoegerung::neu((basis_samples[i] * 2.05).ceil() as usize + max_mod + 16)),
            daempfung: [DaempfungsFilter::neu(); 8],
            dc: [DcBlocker::neu(sr); 8],
            basis_samples,
            mod_hub: std::array::from_fn(|i| (0.22 + 0.35 * (i as f64 / 8.0)) * 0.001 * sr * if i % 2 == 0 { 1.0 } else { -1.0 }),
            drift_tab: MehrphasenLfo::drift_tabelle::<8>(),
            freeze_lim: FeedbackLimiter::neu(sr, 1.05),
            sr,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn koeffizienten_setzen(
        &mut self,
        groesse: f64,
        decay_s: f64,
        bass_mult: f64,
        uebergang_hz: f64,
        daempfung_hz: f64,
        freeze: bool,
    ) {
        let sk = groesse.clamp(0.25, 2.0);
        let satz = DaempfungsSatz::neu(decay_s, bass_mult, uebergang_hz, daempfung_hz, freeze, self.sr);
        let sk_durch_sr = sk / self.sr;
        for i in 0..8 {
            self.daempfung[i].konfigurieren_mit(self.basis_samples[i] * sk_durch_sr, &satz);
        }
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    fn schritt(
        &mut self,
        in_l: f64,
        in_r: f64,
        groesse: f64,
        diffusion: f64,
        mod_tiefe: f64,
        lfo: &MehrphasenLfo,
        tank_drive: f64,
        freeze_aktiv: bool,
    ) -> (f64, f64) {
        let sk = groesse.clamp(0.25, 2.0);
        let er_sk = sk.clamp(0.35, 1.8);

        // Straffe leichte Eingangsdiffusion ins 8-Kanal-FDN
        let dg = 0.48 * diffusion.clamp(0.0, 1.0);
        let fdn_in_l = self.diff[0].schritt(in_l, (self.diff_basis[0] * er_sk).round().max(2.0) as usize, dg);
        let fdn_in_r = self.diff[1].schritt(in_r, (self.diff_basis[1] * er_sk).round().max(2.0) as usize, dg);

        let mut gelesen = [0.0; 8];
        let mt = mod_tiefe.clamp(0.0, 2.0);
        if mt > 1e-6 {
            let basis = lfo.drift_basis();
            for i in 0..8 {
                let m = MehrphasenLfo::drift_aus_basis(&basis, &self.drift_tab[i]) * self.mod_hub[i] * mt;
                let d = (self.basis_samples[i] * sk + m).max(2.0);
                gelesen[i] = self.leitungen[i].lesen_hermite(d);
            }
        } else {
            for i in 0..8 {
                let d = (self.basis_samples[i] * sk).max(2.0);
                gelesen[i] = self.leitungen[i].lesen_hermite(d);
            }
        }

        let mut late_l = 0.0;
        let mut late_r = 0.0;
        for (i, &v) in gelesen.iter().enumerate() {
            let s = if ((i >> 1) & 1) == 0 { 1.0 } else { -1.0 };
            if (i & 1) == 0 {
                late_l += v * s;
            } else {
                late_r += v * s;
            }
        }
        late_l *= 0.36;
        late_r *= 0.36;

        let mut gemischt = gelesen;
        hadamard_8(&mut gemischt);
        let sat = if tank_drive > 1e-4 { Some(AsymTanh::neu(tank_drive, 0.03)) } else { None };
        for i in 0..8 {
            let mut y = self.daempfung[i].schritt(gemischt[i]);
            if let Some(s) = sat {
                y = s.schritt(y);
            }
            y = self.dc[i].schritt(y);
            let vorz = if ((i >> 1) & 1) == 0 { 1.0 } else { -1.0 };
            y += if (i & 1) == 0 { fdn_in_l * 0.42 * vorz } else { fdn_in_r * 0.42 * vorz };
            self.leitungen[i].schreiben(if freeze_aktiv { y.clamp(-1.8, 1.8) } else { y });
        }

        let out_l = late_l * 0.85;
        let out_r = late_r * 0.85;
        if freeze_aktiv {
            self.freeze_lim.schritt(out_l, out_r)
        } else {
            (out_l, out_r)
        }
    }

    fn zuruecksetzen(&mut self) {
        for i in 0..2 {
            self.diff[i].zuruecksetzen();
        }
        for i in 0..8 {
            self.leitungen[i].zuruecksetzen();
            self.daempfung[i].zuruecksetzen();
            self.dc[i].zuruecksetzen();
        }
        self.freeze_lim.zuruecksetzen();
    }
}

/// Echter Federhall: 24.-Ordnung Allpass-Eingangsdispersion + 2 orthogonal gekoppelte
/// Schraubenfeder-Tanks mit eigener 12.-Ordnung Schleifen-Dispersion & sanfter Feder-Sättigung.
struct FederTank {
    /// Eingangs-Dispersionsketten (12 × 2. Ordnung = 24. Ordnung je Kanal -> markantes „Drip/Boing“)
    disp_ein: [DispersionsKette; 2],
    /// Schleifen-Dispersionsketten (6 × 2. Ordnung je Feder -> wachsender Chirp je Reflexion)
    disp_loop: [DispersionsKette; 2],
    federn: [Verzoegerung; 2],
    basis_samples: [f64; 2],
    daempfung: [DaempfungsFilter; 2],
    dc: [DcBlocker; 2],
    tank_hp: [EinpolHochpass; 2],
    tank_lp: [EinpolTiefpass; 2],
    mod_hub: f64,
    freeze_lim: FeedbackLimiter,
    sr: f64,
}

impl FederTank {
    fn neu(sr: f64) -> Self {
        let basis_samples = FEDER_ZEITEN_MS.map(|ms| (ms * 0.001 * sr).max(16.0));
        let max_mod = (0.0032 * sr).ceil() as usize;
        FederTank {
            disp_ein: [
                DispersionsKette::neu(sr, 12, 2150.0, 1.55),
                DispersionsKette::neu(sr, 12, 2320.0, 1.55),
            ],
            disp_loop: [
                DispersionsKette::neu(sr, 6, 1950.0, 1.35),
                DispersionsKette::neu(sr, 6, 2280.0, 1.35),
            ],
            federn: std::array::from_fn(|i| Verzoegerung::neu((basis_samples[i] * 2.1).ceil() as usize + max_mod + 16)),
            basis_samples,
            daempfung: [DaempfungsFilter::neu(); 2],
            dc: [DcBlocker::neu(sr); 2],
            tank_hp: [EinpolHochpass::neu(105.0, sr), EinpolHochpass::neu(105.0, sr)],
            tank_lp: [EinpolTiefpass::neu(6200.0, sr), EinpolTiefpass::neu(6200.0, sr)],
            mod_hub: 0.00055 * sr,
            freeze_lim: FeedbackLimiter::neu(sr, 1.05),
            sr,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn koeffizienten_setzen(
        &mut self,
        groesse: f64,
        diffusion: f64,
        decay_s: f64,
        bass_mult: f64,
        uebergang_hz: f64,
        daempfung_hz: f64,
        freeze: bool,
    ) {
        let sk = groesse.clamp(0.25, 2.0);
        // Größerer Tank -> tiefere Feder-Übergangsfrequenz; Diffusion steuert die Dispersions-Schärfe
        let f_skala = (1.0 / sk.sqrt()).clamp(0.7, 1.45);
        let q = 1.0 + 0.9 * diffusion.clamp(0.0, 1.0);
        self.disp_ein[0].stimmen(2150.0 * f_skala, q);
        self.disp_ein[1].stimmen(2320.0 * f_skala, q);
        self.disp_loop[0].stimmen(1950.0 * f_skala, q * 0.9);
        self.disp_loop[1].stimmen(2280.0 * f_skala, q * 0.9);
        for i in 0..2 {
            // Effektive Umlaufzeit inkl. Schleifen-Dispersion (~2,5 ms)
            let tau_s = (self.basis_samples[i] * sk) / self.sr + 0.0025;
            self.daempfung[i].konfigurieren(tau_s, decay_s, bass_mult, uebergang_hz, daempfung_hz, freeze, self.sr);
            self.tank_lp[i].setzen(daempfung_hz.clamp(2200.0, 9500.0), self.sr);
        }
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    fn schritt(
        &mut self,
        in_l: f64,
        in_r: f64,
        groesse: f64,
        mod_tiefe: f64,
        lfo: &MehrphasenLfo,
        tank_drive: f64,
        freeze_aktiv: bool,
    ) -> (f64, f64) {
        let sk = groesse.clamp(0.25, 2.0);
        let xl = self.disp_ein[0].schritt(in_l);
        let xr = self.disp_ein[1].schritt(in_r);

        let (sin_m, cos_m) = lfo.quadratur();
        let mt = mod_tiefe.clamp(0.0, 2.0);
        let d0 = (self.basis_samples[0] * sk + sin_m * self.mod_hub * mt).max(2.0);
        let d1 = (self.basis_samples[1] * sk + cos_m * self.mod_hub * mt).max(2.0);
        let f0 = self.federn[0].lesen_hermite(d0);
        let f1 = self.federn[1].lesen_hermite(d1);

        // Orthogonale 2×2-Rotation (θ = 0,55 rad): koppelt beide Federn energieerhaltend
        const C: f64 = 0.852_524_522_059_505_7; // cos(0.55)
        const S: f64 = 0.522_687_228_930_659_2; // sin(0.55)
        let k0 = C * f0 + S * f1;
        let k1 = -S * f0 + C * f1;

        let mut out = [0.0; 2];
        let ein = [xl, xr];
        let gek = [k0, k1];
        let eff_drive = 0.42 + tank_drive * 0.65;
        for i in 0..2 {
            let d = self.disp_loop[i].schritt(gek[i]);
            let ged = self.daempfung[i].schritt(d);
            // Sanfte Feder-Wandler-Sättigung + DC-Schutz
            let sat = self.dc[i].schritt(asymmetrisch_tanh(ged, eff_drive, 0.04));
            let neu = sat + ein[i] * 0.72;
            self.federn[i].schreiben(if freeze_aktiv { neu.clamp(-1.8, 1.8) } else { neu });
            out[i] = self.tank_lp[i].schritt(self.tank_hp[i].schritt(f0 * (1.0 - i as f64) + f1 * (i as f64) + ein[i] * 0.18));
        }

        // Leichte Stereo-Verbreiterung zwischen den beiden Federn
        let ol = out[0] * 0.85 + out[1] * 0.30;
        let or = out[1] * 0.85 - out[0] * 0.30;
        if freeze_aktiv {
            self.freeze_lim.schritt(ol, or)
        } else {
            (ol, or)
        }
    }

    fn zuruecksetzen(&mut self) {
        for i in 0..2 {
            self.disp_ein[i].zuruecksetzen();
            self.disp_loop[i].zuruecksetzen();
            self.federn[i].zuruecksetzen();
            self.daempfung[i].zuruecksetzen();
            self.dc[i].zuruecksetzen();
            self.tank_hp[i].zuruecksetzen();
            self.tank_lp[i].zuruecksetzen();
        }
        self.freeze_lim.zuruecksetzen();
    }
}

/// Zustand für knackfreies Umschalten der Hall-Topologie im laufenden Betrieb.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ModusWechsel {
    Stabil,
    Ausblenden,
    Einblenden,
}

/// Das DSP-Gerät OSYNTH Raumhall (`OSY-124`).
pub struct Reverb {
    sr: f64,
    einstellung: ReverbEinstellung,
    bpm: f64,
    // Aktive Topologie & knackfreier Moduswechsel
    aktiver_modus: ReverbModus,
    wechsel: ModusWechsel,
    wechsel_pegel: f64,
    wechsel_schritt: f64,
    // Geglättete Parameter
    g_mix: Einpol,
    g_dry: Einpol,
    g_groesse: Einpol,
    g_diffusion: Einpol,
    g_mod_tiefe: Einpol,
    g_breite: Einpol,
    g_ducking: Einpol,
    g_shimmer: Einpol,
    g_ausgang: Einpol,
    g_freeze_in: Einpol,
    g_frueh_pegel: Einpol,
    g_frueh_send: Einpol,
    g_spaet_pegel: Einpol,
    g_tank_drive: Einpol,
    g_chorus_mix: Einpol,
    g_chorus_hub: Einpol,
    // Pre-Delay (Sanft-Crossfade: kein Pitch-Wobble beim Verstellen des Pre-Delays)
    predelay: [GleitVerzoegerung; 2],
    // Universelle 12-Tap Early-Reflections-Engine (in allen 5 Hall-Modi verfügbar)
    frueh_er: FruehReflexionen,
    // LFO für Tank-Modulation & Ära-Chorus
    lfo: MehrphasenLfo,
    chorus_lfo: MehrphasenLfo,
    aera_chorus: [Verzoegerung; 2],
    // Alle 5 physikalisch eigenständigen Hall-Topologien (vorallokiert -> 0 Alloc im Audio-Thread!)
    hall_fdn: HallFdn16,
    platte: PlatteDattorro,
    raum: RaumEngine,
    feder: FederTank,
    // Ära / Farbe, Ausgangs-HP/LP, Ducking
    aera_stufe: VintageDigitalStufe,
    aus_hp: [TptSvf; 2],
    aus_lp: [TptSvf; 2],
    ducking: DuckingFolger,
    // Samplezähler für blockgrößen-invariante Koeffizienten-Aktualisierung
    sample_zaehler: u64,
    koeff_schmutzig: bool,
    /// Cache für `sqrt(1 - send)` und `sqrt(send)` (spart 2 `sqrt()` je Sample bei ruhendem Regler)
    cache_er_send: f64,
    cache_dir_w: f64,
    cache_er_w: f64,
    /// Stille-Schnellpfad: `false`, solange noch kein Signal ankam oder die Hallfahne komplett auf 0 ausgeklungen ist
    hat_signal: bool,
    stille_proben: usize,
}

impl Reverb {
    pub fn neu(abtastrate: f64, _max_block: usize) -> Self {
        let sr = abtastrate.max(8000.0);
        let e = ReverbEinstellung::default();
        let max_pd = (0.55 * sr).ceil() as usize;
        let max_chorus = (0.016 * sr).ceil() as usize;
        let mut r = Reverb {
            sr,
            einstellung: e.clone(),
            bpm: 120.0,
            aktiver_modus: e.modus,
            wechsel: ModusWechsel::Stabil,
            wechsel_pegel: 1.0,
            wechsel_schritt: 1.0 / (0.014 * sr).max(32.0),
            g_mix: Einpol::neu(e.mix, 0.015, sr, 1e-5),
            g_dry: Einpol::neu(if e.nur_wet { 0.0 } else { 1.0 - e.mix }, 0.015, sr, 1e-5),
            g_groesse: Einpol::neu(e.groesse, 0.040, sr, 1e-5),
            g_diffusion: Einpol::neu(e.diffusion, 0.025, sr, 1e-5),
            g_mod_tiefe: Einpol::neu(e.mod_tiefe, 0.025, sr, 1e-5),
            g_breite: Einpol::neu(e.breite, 0.015, sr, 1e-5),
            g_ducking: Einpol::neu(e.ducking, 0.020, sr, 1e-5),
            g_shimmer: Einpol::neu(e.shimmer_anteil, 0.025, sr, 1e-5),
            g_ausgang: Einpol::neu(db_zu_faktor(e.ausgang_db), 0.015, sr, 1e-5),
            g_freeze_in: Einpol::neu(if e.freeze { 0.0 } else { 1.0 }, 0.018, sr, 1e-5),
            g_frueh_pegel: Einpol::neu(e.frueh_pegel, 0.015, sr, 1e-5),
            g_frueh_send: Einpol::neu(e.frueh_send, 0.015, sr, 1e-5),
            g_spaet_pegel: Einpol::neu(e.spaet_pegel, 0.015, sr, 1e-5),
            g_tank_drive: Einpol::neu(0.0, 0.020, sr, 1e-5),
            g_chorus_mix: Einpol::neu(0.0, 0.020, sr, 1e-5),
            g_chorus_hub: Einpol::neu(0.0, 0.020, sr, 1e-5),
            predelay: [
                GleitVerzoegerung::neu(max_pd, sr, ZeitWechselModus::SanftCrossfade),
                GleitVerzoegerung::neu(max_pd, sr, ZeitWechselModus::SanftCrossfade),
            ],
            frueh_er: FruehReflexionen::neu(sr),
            lfo: MehrphasenLfo::neu(0.0),
            chorus_lfo: MehrphasenLfo::neu(0.17),
            aera_chorus: [Verzoegerung::neu(max_chorus), Verzoegerung::neu(max_chorus)],
            hall_fdn: HallFdn16::neu(sr),
            platte: PlatteDattorro::neu(sr),
            raum: RaumEngine::neu(sr),
            feder: FederTank::neu(sr),
            aera_stufe: VintageDigitalStufe::neu(sr, Self::aera_modus(e.aera)),
            aus_hp: [TptSvf::neu(e.hp_hz, 0.707, sr), TptSvf::neu(e.hp_hz, 0.707, sr)],
            aus_lp: [TptSvf::neu(e.lp_hz, 0.707, sr), TptSvf::neu(e.lp_hz, 0.707, sr)],
            ducking: DuckingFolger::neu(sr),
            sample_zaehler: 0,
            koeff_schmutzig: true,
            cache_er_send: f64::NAN,
            cache_dir_w: 1.0,
            cache_er_w: 0.0,
            hat_signal: false,
            stille_proben: 0,
        };
        r.ziele_aktualisieren();
        r.einrasten();
        r
    }

    fn aera_modus(a: ReverbAera) -> VintageDigitalModus {
        match a {
            ReverbAera::Era1970s => VintageDigitalModus::Era1970s,
            ReverbAera::Era1980s => VintageDigitalModus::Era1980s,
            ReverbAera::Jetzt => VintageDigitalModus::Klar,
        }
    }

    fn predelay_samples(&self) -> f64 {
        let ms = if self.einstellung.predelay_sync {
            self.einstellung.predelay_note.ms_bei_bpm(self.bpm)
        } else {
            self.einstellung.predelay_ms
        };
        (ms.clamp(0.0, 500.0) * 0.001 * self.sr).max(2.0)
    }

    fn ziele_aktualisieren(&mut self) {
        let e = &self.einstellung;
        let (dry, wet) = if e.nur_wet {
            (0.0, 1.0)
        } else {
            // Equal-Power-angelehnte weiche Mischung: trocken bleibt bei kleinen Mix-Werten voll präsent
            let m = e.mix.clamp(0.0, 1.0);
            ((1.0 - m).sqrt(), m.sqrt())
        };
        self.g_dry.ziel(dry);
        self.g_mix.ziel(wet);
        self.g_groesse.ziel(e.groesse);
        self.g_diffusion.ziel(e.diffusion);
        self.g_mod_tiefe.ziel(e.mod_tiefe);
        self.g_breite.ziel(e.breite);
        self.g_ducking.ziel(e.ducking);
        self.g_shimmer.ziel(e.shimmer_anteil);
        self.g_ausgang.ziel(db_zu_faktor(e.ausgang_db));
        self.g_freeze_in.ziel(if e.freeze { 0.0 } else { 1.0 });
        self.g_frueh_pegel.ziel(e.frueh_pegel);
        self.g_frueh_send.ziel(e.frueh_send);
        self.g_spaet_pegel.ziel(e.spaet_pegel);

        let (tank_drive, chorus_mix, chorus_hub_ms) = match e.aera {
            ReverbAera::Era1970s => (0.55, 0.32, 1.30),
            ReverbAera::Era1980s => (0.12, 0.48, 1.90),
            ReverbAera::Jetzt => (0.0, 0.0, 0.0),
        };
        self.g_tank_drive.ziel(tank_drive);
        self.g_chorus_mix.ziel(chorus_mix);
        self.g_chorus_hub.ziel(chorus_hub_ms * 0.001 * self.sr);

        let pd = self.predelay_samples();
        self.predelay[0].ziel_setzen(pd);
        self.predelay[1].ziel_setzen(pd);
        self.aera_stufe.modus_setzen(Self::aera_modus(e.aera));
        self.koeff_schmutzig = true;
    }

    fn koeffizienten_anwenden(&mut self) {
        let e = &self.einstellung;
        let groesse = self.g_groesse.wert();
        let diff = self.g_diffusion.wert();
        // Ära prägt die Tank-Dämpfung proportional, sodass 70s / 80s / Jetzt auch bei
        // niedriger Dämpfung (z. B. Studio Vocal Gold 5,8 kHz) klar hörbar auseinanderliegen
        let damp_eff = match e.aera {
            ReverbAera::Era1970s => (e.daempfung_hz * 0.70).clamp(600.0, 6200.0),
            ReverbAera::Era1980s => (e.daempfung_hz * 1.24).clamp(900.0, 16_000.0),
            ReverbAera::Jetzt => e.daempfung_hz,
        };
        self.frueh_er.koeffizienten_setzen(damp_eff);
        match self.aktiver_modus {
            ReverbModus::Konzertsaal | ReverbModus::Shimmer => {
                self.hall_fdn.koeffizienten_setzen(groesse, e.decay_s, e.bass_mult, e.uebergang_hz, damp_eff, e.freeze, self.sr);
            }
            ReverbModus::Plattenhall => {
                self.platte.koeffizienten_setzen(groesse, e.decay_s, e.bass_mult, e.uebergang_hz, damp_eff, e.freeze);
            }
            ReverbModus::Raum => {
                self.raum.koeffizienten_setzen(groesse, e.decay_s, e.bass_mult, e.uebergang_hz, damp_eff, e.freeze);
            }
            ReverbModus::Federhall => {
                self.feder.koeffizienten_setzen(groesse, diff, e.decay_s, e.bass_mult, e.uebergang_hz, damp_eff, e.freeze);
            }
        }
        for ch in 0..2 {
            self.aus_hp[ch].setzen(e.hp_hz, 0.707, self.sr);
            self.aus_lp[ch].setzen(e.lp_hz, 0.707, self.sr);
        }
        self.koeff_schmutzig = false;
    }

    fn aktiven_tank_leeren(&mut self, modus: ReverbModus) {
        match modus {
            ReverbModus::Konzertsaal | ReverbModus::Shimmer => self.hall_fdn.zuruecksetzen(),
            ReverbModus::Plattenhall => self.platte.zuruecksetzen(),
            ReverbModus::Raum => self.raum.zuruecksetzen(),
            ReverbModus::Federhall => self.feder.zuruecksetzen(),
        }
    }
}

impl Geraet for Reverb {
    fn parameter(&mut self, id: u32, wert: f64) {
        let Some(b) = reverb_param::bereich(id) else { return };
        let w = b.begrenzen(wert);
        let alter_ziel_modus = self.einstellung.modus;
        self.einstellung.setzen(id, w);
        if id == reverb_param::MODUS && self.einstellung.modus != alter_ziel_modus {
            if self.einstellung.modus != self.aktiver_modus {
                self.wechsel = ModusWechsel::Ausblenden;
            }
        }
        self.ziele_aktualisieren();
    }

    fn einrasten(&mut self) {
        self.aktiver_modus = self.einstellung.modus;
        self.wechsel = ModusWechsel::Stabil;
        self.wechsel_pegel = 1.0;
        self.g_mix.einrasten();
        self.g_dry.einrasten();
        self.g_groesse.einrasten();
        self.g_diffusion.einrasten();
        self.g_mod_tiefe.einrasten();
        self.g_breite.einrasten();
        self.g_ducking.einrasten();
        self.g_shimmer.einrasten();
        self.g_ausgang.einrasten();
        self.g_freeze_in.einrasten();
        self.g_frueh_pegel.einrasten();
        self.g_frueh_send.einrasten();
        self.g_spaet_pegel.einrasten();
        self.g_tank_drive.einrasten();
        self.g_chorus_mix.einrasten();
        self.g_chorus_hub.einrasten();
        self.predelay[0].einrasten();
        self.predelay[1].einrasten();
        self.koeffizienten_anwenden();
    }

    fn transport(&mut self, bpm: f64, _spielt: bool, _schlag: f64) {
        if bpm.is_finite() && bpm >= 20.0 && (bpm - self.bpm).abs() > 1e-4 {
            self.bpm = bpm.clamp(20.0, 300.0);
            if self.einstellung.predelay_sync {
                let pd = self.predelay_samples();
                self.predelay[0].ziel_setzen(pd);
                self.predelay[1].ziel_setzen(pd);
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
        // Stille-Schnellpfad: wenn Tank leer/ausgeklungen, kein Freeze, alle Glätter eingerastet und Block komplett still ist
        let glatt_ruht = !self.g_mix.laeuft()
            && !self.g_dry.laeuft()
            && !self.g_groesse.laeuft()
            && !self.g_diffusion.laeuft()
            && !self.g_mod_tiefe.laeuft()
            && !self.g_breite.laeuft()
            && !self.g_ducking.laeuft()
            && !self.g_shimmer.laeuft()
            && !self.g_ausgang.laeuft()
            && !self.g_freeze_in.laeuft()
            && !self.g_frueh_pegel.laeuft()
            && !self.g_frueh_send.laeuft()
            && !self.g_spaet_pegel.laeuft()
            && !self.g_tank_drive.laeuft()
            && !self.g_chorus_mix.laeuft()
            && !self.g_chorus_hub.laeuft();
        if !self.hat_signal && !self.einstellung.freeze && self.wechsel == ModusWechsel::Stabil && glatt_ruht {
            let eingang_still = l[..n].iter().all(|&v| v == 0.0)
                && r[..n].iter().all(|&v| v == 0.0)
                && sidechain.is_none_or(|[sl, sr_b]| sl[..n].iter().all(|&v| v == 0.0) && sr_b[..n].iter().all(|&v| v == 0.0));
            if eingang_still {
                if self.koeff_schmutzig {
                    self.koeffizienten_anwenden();
                }
                let (lfo_rate, chorus_rate) = match self.einstellung.aera {
                    ReverbAera::Era1970s => ((self.einstellung.mod_rate_hz * 0.90).clamp(0.35, 5.0), 0.52),
                    ReverbAera::Era1980s => ((self.einstellung.mod_rate_hz * 1.28).clamp(0.45, 5.0), 0.72),
                    ReverbAera::Jetzt => (self.einstellung.mod_rate_hz, 0.50),
                };
                self.lfo.weiter_n(lfo_rate, self.sr, n);
                self.chorus_lfo.weiter_n(chorus_rate, self.sr, n);
                self.aera_stufe.vorruecken_stille(n);
                if self.aktiver_modus == ReverbModus::Shimmer {
                    self.hall_fdn.vorruecken_stille(n, self.einstellung.shimmer_intervall, self.g_shimmer.wert());
                }
                self.sample_zaehler = self.sample_zaehler.wrapping_add(n as u64);
                let az = &anzeige.reverb;
                az.ducking_db.setzen(0.0);
                az.aktiv.store(false, Ordering::Relaxed);
                return;
            }
            self.hat_signal = true;
            self.stille_proben = 0;
        }

        let mut wet_max_l = 0.0f32;
        let mut wet_max_r = 0.0f32;
        let mut duck_max = 0.0f64;
        let mut block_in_max = 0.0f64;
        let mut block_wet_max = 0.0f64;

        let pd_ziel_ms = if self.einstellung.predelay_sync {
            self.einstellung.predelay_note.ms_bei_bpm(self.bpm)
        } else {
            self.einstellung.predelay_ms
        };
        let pd_direkt = pd_ziel_ms < 0.05 && self.predelay[0].aktuelle_verzoegerung() <= 2.001 && self.predelay[1].aktuelle_verzoegerung() <= 2.001;

        for i in 0..n {
            if self.koeff_schmutzig
                || ((self.sample_zaehler & (KOEFF_TAKT - 1)) == 0 && (self.g_groesse.laeuft() || self.g_diffusion.laeuft()))
            {
                self.koeffizienten_anwenden();
            }
            self.sample_zaehler = self.sample_zaehler.wrapping_add(1);

            let in_l = bereinigen(l[i] as f64);
            let in_r = bereinigen(r[i] as f64);
            block_in_max = block_in_max.max(in_l.abs()).max(in_r.abs());
            let (det_l, det_r) = match sidechain {
                Some([sl, sr_b]) => (bereinigen(sl[i] as f64), bereinigen(sr_b[i] as f64)),
                None => (in_l, in_r),
            };

            let dry_g = self.g_dry.weiter();
            let wet_g = self.g_mix.weiter();
            let groesse = self.g_groesse.weiter();
            let diff = self.g_diffusion.weiter();
            let mod_t = self.g_mod_tiefe.weiter();
            let breite = self.g_breite.weiter();
            let duck_amt = self.g_ducking.weiter();
            let shim_amt = self.g_shimmer.weiter();
            let out_g = self.g_ausgang.weiter();
            let freeze_in = self.g_freeze_in.weiter();
            let frueh_pegel = self.g_frueh_pegel.weiter();
            let frueh_send = self.g_frueh_send.weiter();
            let spaet_pegel = self.g_spaet_pegel.weiter();
            let tank_drive = self.g_tank_drive.weiter();
            let chorus_mix = self.g_chorus_mix.weiter();
            let chorus_hub = self.g_chorus_hub.weiter();

            // Ära-spezifische Modulationstiefe und -rate:
            // * 1970s: deutlich hörbare dunkle Vintage-Modulation (warme Drift)
            // * 1980s: breite, seidige 80er-Chorus-Modulation (~1,9× Hub + Grundbewegung)
            // * Jetzt: neutrale moderne Referenz-Modulation
            let (mod_eff, lfo_rate, chorus_rate) = match self.einstellung.aera {
                ReverbAera::Era1970s => ((mod_t * 1.55 + 0.22).min(1.65), (self.einstellung.mod_rate_hz * 0.90).clamp(0.35, 5.0), 0.52),
                ReverbAera::Era1980s => ((mod_t * 1.95 + 0.30).min(1.90), (self.einstellung.mod_rate_hz * 1.28).clamp(0.45, 5.0), 0.72),
                ReverbAera::Jetzt => (mod_t, self.einstellung.mod_rate_hz, 0.50),
            };
            self.lfo.weiter(lfo_rate, self.sr);
            self.chorus_lfo.weiter(chorus_rate, self.sr);

            // 1. Pre-Delay (nur wenn > 0,05 ms aktiv; bei 0 ms direkter Durchlass ohne Hermite-Lesekosten)
            self.predelay[0].schreiben(in_l);
            self.predelay[1].schreiben(in_r);
            let (pd_l, pd_r) = if pd_direkt {
                (in_l, in_r)
            } else if pd_ziel_ms < 0.05 {
                let _ = self.predelay[0].lesen_und_weiter(0.0);
                let _ = self.predelay[1].lesen_und_weiter(0.0);
                (in_l, in_r)
            } else {
                (self.predelay[0].lesen_und_weiter(0.0), self.predelay[1].lesen_und_weiter(0.0))
            };

            // 2. Universelle 12-Tap Early Reflections + Dragonfly `Early Send` in den Late-Hall-Tank
            let pd_in_l = pd_l * freeze_in;
            let pd_in_r = pd_r * freeze_in;
            let (er_l, er_r) = if frueh_pegel <= 1e-6 && frueh_send <= 1e-6 {
                self.frueh_er.nur_schreiben(pd_in_l, pd_in_r);
                (0.0, 0.0)
            } else {
                self.frueh_er.schritt(pd_in_l, pd_in_r, groesse)
            };
            let send = frueh_send.clamp(0.0, 1.0);
            if send != self.cache_er_send {
                self.cache_er_send = send;
                self.cache_dir_w = (1.0 - send).sqrt();
                self.cache_er_w = send.sqrt();
            }
            let tank_in_l = pd_in_l * self.cache_dir_w + er_l * self.cache_er_w;
            let tank_in_r = pd_in_r * self.cache_dir_w + er_r * self.cache_er_w;

            // 3. Knackfreier Moduswechsel (falls Modus live geändert wurde)
            match self.wechsel {
                ModusWechsel::Stabil => {}
                ModusWechsel::Ausblenden => {
                    self.wechsel_pegel = (self.wechsel_pegel - self.wechsel_schritt).max(0.0);
                    if self.wechsel_pegel <= 0.0 {
                        let neu_m = self.einstellung.modus;
                        // Beim Wechsel zwischen Konzertsaal & Shimmer bleibt das 16-Kanal-FDN warm erhalten
                        let gleiches_fdn = matches!(
                            (self.aktiver_modus, neu_m),
                            (ReverbModus::Konzertsaal, ReverbModus::Shimmer) | (ReverbModus::Shimmer, ReverbModus::Konzertsaal)
                        );
                        self.aktiver_modus = neu_m;
                        if !gleiches_fdn {
                            self.aktiven_tank_leeren(neu_m);
                        }
                        self.koeffizienten_anwenden();
                        self.wechsel = ModusWechsel::Einblenden;
                    }
                }
                ModusWechsel::Einblenden => {
                    self.wechsel_pegel = (self.wechsel_pegel + self.wechsel_schritt).min(1.0);
                    if self.wechsel_pegel >= 1.0 {
                        self.wechsel = if self.aktiver_modus == self.einstellung.modus {
                            ModusWechsel::Stabil
                        } else {
                            ModusWechsel::Ausblenden
                        };
                    }
                }
            }

            // 4. Aktive physikalische Hall-Topologie rechnen (Late Tail)
            let freeze_an = self.einstellung.freeze;
            let (raw_late_l, raw_late_r) = match self.aktiver_modus {
                ReverbModus::Konzertsaal => self.hall_fdn.schritt(
                    tank_in_l,
                    tank_in_r,
                    groesse,
                    diff,
                    mod_eff,
                    &self.lfo,
                    tank_drive,
                    freeze_an,
                    false,
                    0.0,
                    self.einstellung.shimmer_intervall,
                ),
                ReverbModus::Shimmer => self.hall_fdn.schritt(
                    tank_in_l,
                    tank_in_r,
                    groesse,
                    diff,
                    mod_eff,
                    &self.lfo,
                    tank_drive,
                    freeze_an,
                    true,
                    shim_amt,
                    self.einstellung.shimmer_intervall,
                ),
                ReverbModus::Plattenhall => self.platte.schritt(tank_in_l, tank_in_r, groesse, diff, mod_eff, &self.lfo, tank_drive, freeze_an),
                ReverbModus::Raum => self.raum.schritt(tank_in_l, tank_in_r, groesse, diff, mod_eff, &self.lfo, tank_drive, freeze_an),
                ReverbModus::Federhall => self.feder.schritt(tank_in_l, tank_in_r, groesse, mod_eff, &self.lfo, tank_drive, freeze_an),
            };

            let late_l = raw_late_l * self.wechsel_pegel;
            let late_r = raw_late_r * self.wechsel_pegel;

            // 5. Dragonfly Early/Late-Mischung am Wet-Bus
            let mut wl = er_l * frueh_pegel + late_l * spaet_pegel;
            let mut wr = er_r * frueh_pegel + late_r * spaet_pegel;

            // 6. Ära-Stereo-Chorus (in `1980s` breiter seidiger Quadratur-Chorus, in `1970s` warme Drift, in `Jetzt` aus)
            self.aera_chorus[0].schreiben(wl);
            self.aera_chorus[1].schreiben(wr);
            if chorus_mix > 1e-5 {
                let (cs, cc) = self.chorus_lfo.quadratur();
                let base_l = 0.0036 * self.sr;
                let base_r = 0.0044 * self.sr;
                let ch_l = self.aera_chorus[0].lesen_hermite((base_l + cs * chorus_hub).max(2.0));
                let ch_r = self.aera_chorus[1].lesen_hermite((base_r - cc * chorus_hub).max(2.0));
                let keep = (1.0 - 0.30 * chorus_mix).clamp(0.55, 1.0);
                let add = 0.58 * chorus_mix;
                wl = wl * keep + ch_l * add;
                wr = wr * keep + ch_r * add;
            }

            // 7. Ära / Farbe (S&H-Bandbreite, 12-/14-Bit-Körnigkeit, 70s-Körper / 80s-Air-Glanz)
            (wl, wr) = self.aera_stufe.schritt(wl, wr);

            // 8. Ausgangs-HP & LP (nur wenn aktiv im sinnvollen Bereich)
            if self.einstellung.hp_hz > 20.5 {
                wl = self.aus_hp[0].hochpass(wl);
                wr = self.aus_hp[1].hochpass(wr);
            }
            if self.einstellung.lp_hz < 19_900.0 {
                wl = self.aus_lp[0].tiefpass(wl);
                wr = self.aus_lp[1].tiefpass(wr);
            }

            // 9. Stereo-Breite (Mid/Side; Ära 1980s öffnet zusätzlich sanft die Stereobasis)
            let breite_eff = match self.einstellung.aera {
                ReverbAera::Era1980s => (breite * 1.15).min(2.0),
                ReverbAera::Era1970s | ReverbAera::Jetzt => breite,
            };
            let mid = 0.5 * (wl + wr);
            let side = 0.5 * (wl - wr) * breite_eff;
            wl = mid + side;
            wr = mid - side;

            // 10. Ducking auf dem Wet-Signal
            let duck_g = self.ducking.schritt(det_l, det_r, duck_amt);
            duck_max = duck_max.max(self.ducking.minderung_db());
            wl *= duck_g;
            wr *= duck_g;

            block_wet_max = block_wet_max.max(wl.abs()).max(wr.abs());
            wet_max_l = wet_max_l.max((wl * wet_g).abs() as f32);
            wet_max_r = wet_max_r.max((wr * wet_g).abs() as f32);

            let yl = bereinigen((in_l * dry_g + wl * wet_g) * out_g);
            let yr = bereinigen((in_r * dry_g + wr * wet_g) * out_g);
            l[i] = yl as f32;
            r[i] = yr as f32;
        }

        if block_in_max == 0.0 && block_wet_max < 1e-12 && !self.einstellung.freeze && self.wechsel == ModusWechsel::Stabil {
            self.stille_proben = self.stille_proben.saturating_add(n);
            if self.stille_proben >= (self.sr as usize) {
                self.aktiven_tank_leeren(self.aktiver_modus);
                self.frueh_er.zuruecksetzen();
                self.predelay[0].zuruecksetzen();
                self.predelay[1].zuruecksetzen();
                self.hat_signal = false;
            }
        } else {
            self.stille_proben = 0;
        }

        let az = &anzeige.reverb;
        az.wet_spitze[0].anheben(wet_max_l);
        az.wet_spitze[1].anheben(wet_max_r);
        az.ducking_db.setzen(duck_max as f32);
        az.aktiv.store(wet_max_l > 1e-4 || wet_max_r > 1e-4, Ordering::Relaxed);
    }

    fn zuruecksetzen(&mut self) {
        self.predelay[0].zuruecksetzen();
        self.predelay[1].zuruecksetzen();
        self.frueh_er.zuruecksetzen();
        self.aera_chorus[0].zuruecksetzen();
        self.aera_chorus[1].zuruecksetzen();
        self.hall_fdn.zuruecksetzen();
        self.platte.zuruecksetzen();
        self.raum.zuruecksetzen();
        self.feder.zuruecksetzen();
        self.aera_stufe.zuruecksetzen();
        self.aus_hp[0].zuruecksetzen();
        self.aus_hp[1].zuruecksetzen();
        self.aus_lp[0].zuruecksetzen();
        self.aus_lp[1].zuruecksetzen();
        self.ducking.zuruecksetzen();
        self.lfo.zuruecksetzen(0.0);
        self.chorus_lfo.zuruecksetzen(0.17);
        self.wechsel = ModusWechsel::Stabil;
        self.wechsel_pegel = 1.0;
        self.aktiver_modus = self.einstellung.modus;
        self.sample_zaehler = 0;
        self.koeff_schmutzig = true;
        self.hat_signal = false;
        self.stille_proben = 0;
    }
}
