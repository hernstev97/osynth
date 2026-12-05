//! OSYNTH Opto-2A (`OSY-231`): Physikalischer Röhren-Opto-Leveler.
//!
//! ## Topologie (0 Samples gemeldete Latenz, Zero-Alloc, Stille exakt `0.0`)
//! 1. **Übertrager-Eingangs-Voicing (f64, TPT-SVF):** dezente Tiefen-Straffung (18 Hz),
//!    subtile Tiefmitten-Wärme (+0,85 dB @ 180 Hz) und seidiger Höhen-Roll-Off (15,5 kHz).
//! 2. **Feedback-Spannungsteiler + T4B-[`OptoZelle`]:**
//!    - Sidechain-Pfad mit schaltbarem `SC-HPF` (`20…300 Hz`, 12 dB/Okt) und `R37 Emphasis`
//!      (Höhen-Shelf `+0…+9 dB @ 1,8 kHz`).
//!    - 8-ms-RMS-Energieintegration (EL-Panel-Anregung) speist die geschlossene
//!      Feedback-Schleife (`Komp` ~3,6:1 weiches 10-dB-Knie vs. `Limit` ~12:1 straffes 5-dB-Knie).
//!    - Gemeinsame [`OptoZelle`] (`bausteine::huellkurve`): weicher S-förmiger Attack (~10 ms
//!      in Komp, schneller in Limit), gekoppeltes 2-Zustands-Release (erste Hälfte ~55 ms +
//!      langsamer Gedächtnis-Nachlauf 0,45–3,2 s proportional zu Dauer × Kompressionstiefe;
//!      nicht-exponentiell `tau_r2 < 0,90`).
//!    - Wahlweise `Stereo-Link` (gemeinsamer Detektor) oder `Dual-Mono` (zwei unabhängige Zellen).
//! 3. **Aufholverstärkung (`Gain`) + gemeinsame [`RoehrenStufe`]:**
//!    - 4×-überabgetastete ADAA1-Röhren-/Übertrager-Stufe mit starker H2-Dominanz (`H2 > H3 + 8 dB`),
//!      Übertrager-Bass-Fluss (+4,6 dB @ 250 Hz), echtem Eingangspegel-Einfluss und seidigem
//!      Oberton-Roll-Off (9,8 kHz). Bei Stille exakt `0.0` (kein Eigenrauschen).
//! 4. **Parallel-`Mix` & `Ausgang`-Trim** (phasenstarr, klickfrei geglättet).
use crate::bausteine::analog::{RoehrenParam, RoehrenStufe};
use crate::bausteine::filter::{Art, Entwerfer, Kaskade, MAX_TEILE, Satz, Teil, Vorgabe};
use crate::bausteine::glaettung::Rampe;
use crate::bausteine::huellkurve::{Leistungsmittel, OptoZelle, OptoZelleZeit, db_leistung, koeff, linear};
use crate::{Anzeige, AtomF32, Geraet};
use osynth_modell::opto2a::{Opto2aEinstellung, Opto2aModus, Opto2aStereoModus, opto2a_param};
use std::sync::atomic::{AtomicBool, Ordering};

/// Glättungszeit für stetige Parameter in Sekunden.
const GLEIT_S: f64 = 0.020;
/// Filter-Umbauzeit für SC-HPF / R37 in Sekunden.
const FILTER_GLEIT_S: f64 = 0.025;
/// RMS-Integrationszeit für die EL-Panel-Anregung (Sekunden).
const RMS_S: f64 = 0.008;
/// VU-Ballistik-Zeitkonstante (~300 ms Integration).
const VU_S: f64 = 0.160;
/// Maximale Dämpfung der CdS-Fotozelle in dB (physikalisches Hell/Dunkel-Verhältnis).
const MAX_GR_DB: f64 = 36.0;
/// Stapel-Blockgröße für Zero-Alloc-Filterverarbeitung.
const CHUNK: usize = 64;

/// Anzeige-Brücke von OSYNTH Opto-2A (Audio-Thread schreibt, Oberfläche liest).
pub struct Opto2aAnzeige {
    /// Aktuelle Pegelminderung in dB (≥ 0)
    pub gr_db: AtomF32,
    /// Maximale Pegelminderung seit dem letzten Lesen (`tauschen(0.0)`)
    pub gr_max_db: AtomF32,
    /// VU-Ausgangspegel in dBFS (ballistisch geglättet, `−18 dBFS = 0 VU` bei `+4`)
    pub vu_db: AtomF32,
    /// Signal oder Kompression aktiv (für 0-Hz-Idle in der Oberfläche)
    pub aktiv: AtomicBool,
}

impl Opto2aAnzeige {
    pub fn neu() -> Self {
        Opto2aAnzeige {
            gr_db: AtomF32::neu(0.0),
            gr_max_db: AtomF32::neu(0.0),
            vu_db: AtomF32::neu(-120.0),
            aktiv: AtomicBool::new(false),
        }
    }
}

/// Weicher Knie-Übergang `soft_plus(u, knie)`: `0` für `u <= -knie/2`, quadratisch im Knie,
/// exakt `u` für `u >= +knie/2`.
#[inline(always)]
fn weich_plus(u: f64, knie: f64) -> f64 {
    let h = 0.5 * knie;
    if u <= -h {
        0.0
    } else if u >= h {
        u
    } else {
        let t = u + h;
        0.5 * t * t / knie
    }
}

/// Sanfte Decke bei `MAX_GR_DB` (verhindert hartes Abknicken bei extremen Pegeln).
#[inline(always)]
fn gr_decke(gr: f64) -> f64 {
    if gr <= 0.0 {
        return 0.0;
    }
    let weich = 4.0;
    let start = MAX_GR_DB - weich;
    if gr <= start {
        gr
    } else {
        start + weich * ((gr - start) / weich).tanh()
    }
}

/// Rechnendes Gerät OSYNTH Opto-2A.
pub struct Opto2a {
    abtastrate: f64,
    entwerfer: Entwerfer,
    e: Opto2aEinstellung,
    dirty_sc: bool,

    // Stereo-Filterkaskaden (Eingangs-Übertrager + Sidechain)
    voicing: Kaskade,
    sc_hpf: Kaskade,
    sc_r37: Kaskade,
    sc_hpf_an: bool,
    sc_r37_an: bool,

    // Detektor & physikalische T4B-OptoZelle (L & R für Dual-Mono / Link)
    rms: [Leistungsmittel; 2],
    a_rms: f64,
    zelle: [OptoZelle; 2],
    zelle_zeit: OptoZelleZeit,

    // Röhren- & Übertrager-Aufholstufe (shared `RoehrenStufe`)
    roehre: [RoehrenStufe; 2],

    // Klickfreie Parameter-Rampen
    r_pr: Rampe,
    r_gain: Rampe,
    r_mix: Rampe,
    r_aus: Rampe,
    r_waerme: Rampe,
    r_limit: Rampe,

    // VU-Meter-Ballistik
    vu_leistung: f64,
    a_vu: f64,
}

impl Opto2a {
    pub fn neu(abtastrate: f64, _max_block: usize) -> Self {
        let sr = abtastrate.max(1000.0);
        let entwerfer = Entwerfer::ohne_korrektur(sr);

        let mut voicing = Kaskade::neu();
        voicing.setzen(&Self::voicing_satz(&entwerfer));

        // T4B-OptoZelle: schneller EL-Pol (1,2 ms), 32 ms Grund-Attack (in Feedback-Schleife
        // ergibt sich ~10 ms in Komp und ~3,5 ms in Limit ohne Überschwinger!), 55 ms schnelle
        // Release-Hälfte + 0,45..3,2 s Gedächtnis-Nachlauf (`tau_r2 < 0,90`).
        let zelle_zeit = OptoZelleZeit {
            a_el_auf: koeff(0.0012, sr),
            a_el_ab: koeff(0.0040, sr),
            a_attack: koeff(0.032, sr),
            a_rel_schnell: koeff(0.055, sr),
            a_lade: koeff(0.28, sr),
            a_mem_auf: koeff(0.90, sr),
            a_mem_ab: koeff(3.2, sr),
            anteil_langsam: 0.27,
            tau_lang_min_s: 0.45,
            tau_lang_max_s: 3.2,
            bezug_db: 7.5,
            sprung_beschleunigung: 0.0,
            inv_sr: 1.0 / sr,
        };

        let mut roehre = [RoehrenStufe::neu(sr), RoehrenStufe::neu(sr)];
        for r in &mut roehre {
            r.konfigurieren(250.0, 4.6, 9_800.0);
        }

        let e = Opto2aEinstellung::default();
        let mut g = Opto2a {
            abtastrate: sr,
            entwerfer,
            e: e.clone(),
            dirty_sc: true,
            voicing,
            sc_hpf: Kaskade::neu(),
            sc_r37: Kaskade::neu(),
            sc_hpf_an: false,
            sc_r37_an: false,
            rms: [Leistungsmittel::default(); 2],
            a_rms: koeff(RMS_S, sr),
            zelle: [OptoZelle::default(); 2],
            zelle_zeit,
            roehre,
            r_pr: Rampe::neu(e.peak_reduction, GLEIT_S, sr),
            r_gain: Rampe::neu(linear(e.gain_db), GLEIT_S, sr),
            r_mix: Rampe::neu(e.mix, GLEIT_S, sr),
            r_aus: Rampe::neu(linear(e.ausgang_db), GLEIT_S, sr),
            r_waerme: Rampe::neu(e.waerme, GLEIT_S, sr),
            r_limit: Rampe::neu(if e.modus == Opto2aModus::Limit { 1.0 } else { 0.0 }, GLEIT_S, sr),
            vu_leistung: 0.0,
            a_vu: koeff(VU_S, sr),
        };
        g.sc_filter_aktualisieren(true);
        g
    }

    fn voicing_satz(entwerfer: &Entwerfer) -> Satz {
        let sr = entwerfer.abtastrate();
        let mut satz = Satz { teile: [Teil::DURCHLASS; MAX_TEILE], n: 0 };
        let s_hp = entwerfer.satz(&Vorgabe::hochpass(18.0, 1));
        if s_hp.n > 0 {
            satz.teile[satz.n] = s_hp.teile[0];
            satz.n += 1;
        }
        let s_warm = entwerfer.satz(&Vorgabe::glocke(180.0, 0.85, 0.72));
        if s_warm.n > 0 {
            satz.teile[satz.n] = s_warm.teile[0];
            satz.n += 1;
        }
        if 15_500.0 < 0.44 * sr {
            let s_lp = entwerfer.satz(&Vorgabe::tiefpass(15_500.0, 1));
            if s_lp.n > 0 {
                satz.teile[satz.n] = s_lp.teile[0];
                satz.n += 1;
            }
        }
        satz
    }

    fn sc_filter_aktualisieren(&mut self, sofort: bool) {
        self.dirty_sc = false;
        let schritte = if sofort { 0 } else { (FILTER_GLEIT_S * self.abtastrate).round() as u32 };

        self.sc_hpf_an = self.e.sc_hpf_hz > 20.5;
        let hpf_satz = if self.sc_hpf_an {
            self.entwerfer.satz(&Vorgabe::hochpass(self.e.sc_hpf_hz.clamp(20.0, 300.0), 2))
        } else {
            Satz::DURCHLASS
        };
        if sofort {
            self.sc_hpf.setzen(&hpf_satz);
        } else {
            self.sc_hpf.ziel(&hpf_satz, schritte);
        }

        let r37_db = self.e.r37_emphasis.clamp(0.0, 1.0) * 9.0;
        self.sc_r37_an = r37_db > 0.05;
        let r37_satz = if self.sc_r37_an {
            self.entwerfer.satz(&Vorgabe::neu(Art::HoehenShelf, 1_800.0, r37_db, 0.707, 2))
        } else {
            Satz::DURCHLASS
        };
        if sofort {
            self.sc_r37.setzen(&r37_satz);
        } else {
            self.sc_r37.ziel(&r37_satz, schritte);
        }
    }

    #[inline(always)]
    fn feedback_ziel_db(e_fb_db: f64, pr: f64, limit_anteil: f64) -> f64 {
        if pr <= 0.05 {
            return 0.0;
        }
        let pr_n = (pr / 100.0).clamp(0.0, 1.0);
        let schwelle = -2.0 - 44.0 * pr_n.powf(0.85);
        let k_loop = 2.6 + limit_anteil * (11.0 - 2.6);
        let knie = 10.0 - limit_anteil * 5.0;
        let einlauf = (pr / 5.0).clamp(0.0, 1.0);
        let ueber = weich_plus(e_fb_db - schwelle, knie);
        gr_decke(einlauf * k_loop * ueber)
    }

    #[inline(always)]
    fn roehren_param(waerme: f64, gr_db: f64, gain_db: f64) -> RoehrenParam {
        if waerme <= 1e-4 {
            return RoehrenParam::default();
        }
        let gain_drive = 1.0 + (gain_db.max(0.0) / 36.0) * 0.45;
        let gr_drive = 1.0 + (gr_db / 20.0).min(1.0) * 0.35;
        let skal = waerme * gain_drive * gr_drive;
        RoehrenParam {
            h2: (0.036 * skal).min(0.11),
            h3: (0.0062 * skal).min(0.025),
            h5: (0.0011 * skal).min(0.006),
            pegel_einfluss: 0.65,
        }
    }
}

impl Geraet for Opto2a {
    fn parameter(&mut self, id: u32, wert: f64) {
        use opto2a_param::*;
        if !wert.is_finite() {
            return;
        }
        self.e.setzen(id, wert);
        match id {
            PEAK_REDUCTION => self.r_pr.ziel(self.e.peak_reduction),
            GAIN_DB => self.r_gain.ziel(linear(self.e.gain_db)),
            MODUS => self.r_limit.ziel(if self.e.modus == Opto2aModus::Limit { 1.0 } else { 0.0 }),
            R37_EMPHASIS | SC_HPF_HZ => self.dirty_sc = true,
            MIX => self.r_mix.ziel(self.e.mix),
            AUSGANG_DB => self.r_aus.ziel(linear(self.e.ausgang_db)),
            WAERME => self.r_waerme.ziel(self.e.waerme),
            _ => {}
        }
    }

    fn einrasten(&mut self) {
        self.r_pr.setzen(self.e.peak_reduction);
        self.r_gain.setzen(linear(self.e.gain_db));
        self.r_mix.setzen(self.e.mix);
        self.r_aus.setzen(linear(self.e.ausgang_db));
        self.r_waerme.setzen(self.e.waerme);
        self.r_limit.setzen(if self.e.modus == Opto2aModus::Limit { 1.0 } else { 0.0 });
        self.sc_filter_aktualisieren(true);
    }

    fn prozess(&mut self, l: &mut [f32], r: &mut [f32], sidechain: Option<[&[f32]; 2]>, anzeige: &Anzeige) {
        if self.dirty_sc {
            self.sc_filter_aktualisieren(false);
        }
        let n = l.len().min(r.len());
        let dual_mono = self.e.stereo_modus == Opto2aStereoModus::DualMono;
        let sc_hpf_rechnen = self.sc_hpf_an || !self.sc_hpf.ruht();
        let sc_r37_rechnen = self.sc_r37_an || !self.sc_r37.ruht();

        let mut gr_max = 0.0f64;
        let mut gr_ende = 0.0f64;
        let mut spitze_block = 0.0f64;

        let mut dry_l = [0.0f64; CHUNK];
        let mut dry_r = [0.0f64; CHUNK];
        let mut vl = [0.0f64; CHUNK];
        let mut vr = [0.0f64; CHUNK];
        let mut sl = [0.0f64; CHUNK];
        let mut sr_b = [0.0f64; CHUNK];

        let mut off = 0;
        while off < n {
            let m = (n - off).min(CHUNK);
            for k in 0..m {
                let dl = if l[off + k].is_finite() { l[off + k] as f64 } else { 0.0 };
                let dr = if r[off + k].is_finite() { r[off + k] as f64 } else { 0.0 };
                dry_l[k] = dl;
                dry_r[k] = dr;
                vl[k] = dl;
                vr[k] = dr;
            }
            // 1. Subtiles Übertrager-Eingangs-Voicing (Stereo-Kaskade)
            self.voicing.prozess_stereo(&mut vl[..m], &mut vr[..m]);

            // 2. Sidechain-Quelle & Filter
            match sidechain {
                Some([scl, scr]) => {
                    for k in 0..m {
                        sl[k] = if scl[off + k].is_finite() { scl[off + k] as f64 } else { 0.0 };
                        sr_b[k] = if scr[off + k].is_finite() { scr[off + k] as f64 } else { 0.0 };
                    }
                }
                None => {
                    sl[..m].copy_from_slice(&vl[..m]);
                    sr_b[..m].copy_from_slice(&vr[..m]);
                }
            }
            if sc_hpf_rechnen {
                self.sc_hpf.prozess_stereo(&mut sl[..m], &mut sr_b[..m]);
            }
            if sc_r37_rechnen {
                self.sc_r37.prozess_stereo(&mut sl[..m], &mut sr_b[..m]);
            }

            // 3. Sample-Schleife: RMS, T4B-OptoZelle, Gain, Röhre, Mix, Ausgang
            for k in 0..m {
                let pr = self.r_pr.weiter();
                let gain = self.r_gain.weiter();
                let mix = self.r_mix.weiter();
                let aus = self.r_aus.weiter();
                let waerme = self.r_waerme.weiter();
                let limit = self.r_limit.weiter();

                let p_l = self.rms[0].schritt(sl[k] * sl[k], self.a_rms);
                let p_r = self.rms[1].schritt(sr_b[k] * sr_b[k], self.a_rms);

                let (gr_l, gr_r) = if dual_mono {
                    let fb_l = db_leistung(p_l) - self.zelle[0].wert();
                    let fb_r = db_leistung(p_r) - self.zelle[1].wert();
                    let z_l = Self::feedback_ziel_db(fb_l, pr, limit);
                    let z_r = Self::feedback_ziel_db(fb_r, pr, limit);
                    (
                        self.zelle[0].schritt(z_l, &self.zelle_zeit),
                        self.zelle[1].schritt(z_r, &self.zelle_zeit),
                    )
                } else {
                    let p_link = p_l.max(p_r);
                    let fb = db_leistung(p_link) - self.zelle[0].wert();
                    let ziel = Self::feedback_ziel_db(fb, pr, limit);
                    let gr = self.zelle[0].schritt(ziel, &self.zelle_zeit);
                    self.zelle[1] = self.zelle[0];
                    (gr, gr)
                };

                let gr_anzeige = gr_l.max(gr_r);
                if gr_anzeige > gr_max {
                    gr_max = gr_anzeige;
                }
                gr_ende = gr_anzeige;

                let att_l = linear(-gr_l);
                let att_r = if dual_mono { linear(-gr_r) } else { att_l };
                let post_l = vl[k] * att_l * gain;
                let post_r = vr[k] * att_r * gain;

                let rp_l = Self::roehren_param(waerme, gr_l, self.e.gain_db);
                let rp_r = if dual_mono { Self::roehren_param(waerme, gr_r, self.e.gain_db) } else { rp_l };
                let wet_l = post_l + self.roehre[0].schritt(post_l, rp_l);
                let wet_r = post_r + self.roehre[1].schritt(post_r, rp_r);

                let out_l = (dry_l[k] + (wet_l - dry_l[k]) * mix) * aus;
                let out_r = (dry_r[k] + (wet_r - dry_r[k]) * mix) * aus;

                let sp = out_l.abs().max(out_r.abs());
                if sp > spitze_block {
                    spitze_block = sp;
                }
                let p_out = 0.5 * (out_l * out_l + out_r * out_r);
                self.vu_leistung = p_out + self.a_vu * (self.vu_leistung - p_out);

                l[off + k] = if out_l.is_finite() { out_l as f32 } else { 0.0 };
                r[off + k] = if out_r.is_finite() { out_r as f32 } else { 0.0 };
            }
            off += m;
        }

        // Ausklang-Reste unter −240 dBFS beruhigen → echte Stille exakt 0.0
        self.voicing.beruhigen(1.0e-12);
        self.sc_hpf.beruhigen(1.0e-12);
        self.sc_r37.beruhigen(1.0e-12);
        for ch in 0..2 {
            self.roehre[ch].beruhigen();
        }
        if self.vu_leistung < 1.0e-14 {
            self.vu_leistung = 0.0;
        }

        let vu_db = if self.vu_leistung > 0.0 { db_leistung(self.vu_leistung) as f32 } else { -120.0 };
        anzeige.minderung_db.setzen(gr_ende as f32);
        anzeige.minderung_max_db.anheben(gr_max as f32);
        anzeige.opto2a.gr_db.setzen(gr_ende as f32);
        anzeige.opto2a.gr_max_db.anheben(gr_max as f32);
        anzeige.opto2a.vu_db.setzen(vu_db);
        anzeige.opto2a.aktiv.store(spitze_block > 1.0e-6 || gr_ende > 0.05 || vu_db > -70.0, Ordering::Relaxed);
    }

    fn zuruecksetzen(&mut self) {
        self.voicing.zuruecksetzen();
        self.sc_hpf.zuruecksetzen();
        self.sc_r37.zuruecksetzen();
        for ch in 0..2 {
            self.rms[ch].zuruecksetzen();
            self.zelle[ch].zuruecksetzen();
            self.roehre[ch].zuruecksetzen();
        }
        self.vu_leistung = 0.0;
    }

    fn latenz(&self) -> usize {
        0
    }
}
