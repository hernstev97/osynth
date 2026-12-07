//! Rechenkern des Kompressors (`OSY-58` / Schärfung `OSY-72`): der Signalweg je Sample.
//!
//! ```text
//! Eingang ─ Eingangspegel ─┬───────────────── × Faktor ─ Signal-Voicing ─ Färbung ─ Make-up ─ Verzerrung ─┐
//!                          │                      ▲                                                       │
//!                          │ (oder ext. Sidechain)│                                                       ▼
//!                          ├─ SC-Filter ─ Det.-Voicing ─ Detektor ─ Kennlinie ─ Ballistik       Mix ─ Limiter ─ Ausgang
//!                          │      └──────────────── Abhören ──────────────────────────────────────────────▲
//!                          └─ trocken (durch den linearen Zwilling der Verzerrung) ─────────▲
//! ```
//!
//! ## Null-Test-Regel
//! * Alle acht Stile (OSY-62) haben einen neutralen Signalweg ohne Färbung: Ohne Pegelminderung,
//!   Verzerrung und Limiter ist der Ausgang **Bit für Bit der Eingang**. **Stille bleibt exakt
//!   `0.0`** (kein Rauschen).
//! * Signalweg-Voicing und Färbung (H2+H3+H5) sind als Bausteine in der Tabelle vorhanden
//!   (`Schaltung::signal_voicing`, `Schaltung::klirr`) und ruhen ohne Rechenkosten, solange ein
//!   Stil sie nicht nutzt.
use super::faerbung::Faerbung;
use super::kennlinie::{Kennlinie, auto_gain_db};
use super::limiter::Limiter;
use super::naht::{DetektorFilter, Gleiter, PegelGleiter, SeitenFilter, SignalVoicingFilter};
use super::schaltung::{ReleaseArt, ReleaseForm, Schaltung, Topologie, Zeiten, regler_verfuegbar};
use super::verzerrung::Verzerrer;
use crate::bausteine::analog::RoehrenParam;
use crate::bausteine::huellkurve::{
    GleitMaximum, Leistungsmittel, OptoZelle, OptoZelleZeit, RUHE, Verknuepfung, WahreSpitze, ZweiStufen, ZweiStufenZeit, db, db_leistung, koeff, leistung, linear,
    release_entkoppelt,
};
use crate::bausteine::ueberabtastung::{Halbband, Hoch2};
use crate::{Anzeige, Geraet};
use osynth_modell::{EigenArt, EigenGeraet, Erkennung, KompTyp, Messart, komp_param};
use std::sync::atomic::Ordering;

/// Dauer einer Parameterfahrt (Pegel, Kennlinie, Mix, Färbung)
const GLEIT_S: f64 = 0.020;
/// Dauer der Blenden (Abhören, Filter an/aus, Limiter an/aus, Typwechsel)
const BLENDE_S: f64 = 0.010;
/// Größte Haltezeit, für die reserviert wird
const HALTEN_MAX_S: f64 = 0.050;
/// Kurzer Spitzenhalter (0,6 ms) im gemischten Peak+RMS-Detektor: überbrückt ab ~1 kHz eine
/// Halbwelle, sodass hohe Töne bei sehr kurzem Release kein Schwebungs-Aliasing erzeugen.
const SPITZE_HALT_S: f64 = 0.0006;
/// Zeitkonstante des trägen Mittels der Pegelminderung (für die Färbung „beim Einsetzen“)
const TRAEGE_S: f64 = 0.3;

pub struct Kompressor {
    abtastrate: f64,
    ziel: EigenGeraet,
    geaendert: bool,
    typ: KompTyp,

    // gleitende Größen
    ein: PegelGleiter,
    makeup: PegelGleiter,
    aus: PegelGleiter,
    mix: Gleiter,
    lim_schwelle: Gleiter,
    lim_an: Gleiter,
    k_schwelle: Gleiter,
    k_steigung: Gleiter,
    k_knie: Gleiter,
    k_grenze: Gleiter,
    k_weich: Gleiter,
    // Färbung (H2 + H3 + H5 + Pegel-Einfluss)
    f_h2_grund: Gleiter,
    f_h2_fest: Gleiter,
    f_h2_je_db: Gleiter,
    f_h2_max: Gleiter,
    f_h3_grund: Gleiter,
    f_fest: Gleiter,
    f_je_db: Gleiter,
    f_einsatz: Gleiter,
    f_h5: Gleiter,
    f_max: Gleiter,
    f_pegel: Gleiter,
    abhoeren: Gleiter,

    // sofort wirkende Größen
    verknuepfung: Verknuepfung,
    rms: bool,
    /// Anteil der Spitze an der Detektorleistung (1 = reine Spitze), siehe `Schaltung::spitze_anteil`
    spitze_anteil: f64,
    a_rms: f64,
    automatik: bool,
    opto_modus: bool,
    pumpen_modus: bool,
    pumpen_dauer_s: f64,
    rueck: bool,
    a_attack: f64,
    zeit: ZweiStufenZeit,
    opto_zeit: OptoZelleZeit,
    halten: usize,
    verzweigt: bool,
    a_traege: f64,

    // Zustand
    mittel: Leistungsmittel,
    spitze: WahreSpitze,
    spitze_halt: GleitMaximum,
    spitze_lief: bool,
    hoch_rms: [Hoch2; 2],
    halter: ZweiStufen,
    opto: OptoZelle,
    pumpen_wert: f64,
    pumpen_spitze: f64,
    pumpen_geschw: f64,
    haltezeit: GleitMaximum,
    gr: f64,
    gr_traege: f64,
    gr_angewandt: f64,
    versatz: f64,
    versatz_schritt: f64,
    typ_gewechselt: bool,
    filter: SeitenFilter,
    detektor_voicing: DetektorFilter,
    signal_voicing: SignalVoicingFilter,
    // Arbeitspuffer je Teilblock (außerhalb des Audio-Threads reserviert)
    xl: Box<[f64]>,
    xr: Box<[f64]>,
    dl: Box<[f64]>,
    dr: Box<[f64]>,
    bl: Box<[f64]>,
    br: Box<[f64]>,
    cl: Box<[f64]>,
    cr: Box<[f64]>,
    gr_puffer: Box<[f64]>,
    faerbung: [Faerbung; 2],
    verzerrer: Verzerrer,
    limiter: Limiter,
    limiter_lief: bool,
}

impl Kompressor {
    pub fn neu(abtastrate: f64, max_block: usize) -> Kompressor {
        let sr = abtastrate.max(1.0);
        let g = |start: f64| Gleiter::neu(start, GLEIT_S, sr);
        let b = |start: f64| Gleiter::neu(start, BLENDE_S, sr);
        let puffer = || vec![0.0f64; max_block.max(64)].into_boxed_slice();
        let sp_halt_n = (SPITZE_HALT_S * sr).round().max(1.0) as usize;
        let mut spitze_halt = GleitMaximum::neu(sp_halt_n);
        spitze_halt.fenster(sp_halt_n);
        let mut k = Kompressor {
            abtastrate: sr,
            ziel: EigenArt::Kompressor.standard(),
            geaendert: true,
            typ: KompTyp::Klar,
            ein: PegelGleiter::neu(GLEIT_S, sr, 0.0),
            makeup: PegelGleiter::neu(GLEIT_S, sr, 0.0),
            aus: PegelGleiter::neu(GLEIT_S, sr, 0.0),
            mix: g(1.0),
            lim_schwelle: g(0.0),
            lim_an: b(0.0),
            k_schwelle: g(0.0),
            k_steigung: g(0.0),
            k_knie: g(0.0),
            k_grenze: g(0.0),
            k_weich: g(0.0),
            f_h2_grund: g(0.0),
            f_h2_fest: g(0.0),
            f_h2_je_db: g(0.0),
            f_h2_max: g(0.0),
            f_h3_grund: g(0.0),
            f_fest: g(0.0),
            f_je_db: g(0.0),
            f_einsatz: g(0.0),
            f_h5: g(0.0),
            f_max: g(0.0),
            f_pegel: g(0.0),
            abhoeren: b(0.0),
            verknuepfung: Verknuepfung::Max,
            rms: false,
            spitze_anteil: 1.0,
            a_rms: 0.0,
            automatik: false,
            opto_modus: false,
            pumpen_modus: false,
            pumpen_dauer_s: 0.105,
            rueck: false,
            a_attack: 0.0,
            zeit: ZweiStufenZeit { attack: 0.0, release_schnell: 0.0, uebergang: 0.0, release_langsam: 0.0, anteil: 0.0 },
            opto_zeit: OptoZelleZeit::t4b(sr),
            halten: 0,
            verzweigt: false,
            a_traege: koeff(TRAEGE_S, sr),
            mittel: Leistungsmittel::default(),
            spitze: WahreSpitze::neu(),
            spitze_halt,
            spitze_lief: false,
            hoch_rms: [Hoch2::neu(Halbband::stufe1()); 2],
            halter: ZweiStufen::default(),
            opto: OptoZelle::default(),
            pumpen_wert: 0.0,
            pumpen_spitze: 0.0,
            pumpen_geschw: 0.0,
            haltezeit: GleitMaximum::neu((HALTEN_MAX_S * sr) as usize),
            gr: 0.0,
            gr_traege: 0.0,
            gr_angewandt: 0.0,
            versatz: 0.0,
            versatz_schritt: 0.0,
            typ_gewechselt: false,
            filter: SeitenFilter::neu(sr),
            detektor_voicing: DetektorFilter::neu(sr),
            signal_voicing: SignalVoicingFilter::neu(sr),
            xl: puffer(),
            xr: puffer(),
            dl: puffer(),
            dr: puffer(),
            bl: puffer(),
            br: puffer(),
            cl: puffer(),
            cr: puffer(),
            gr_puffer: puffer(),
            faerbung: [Faerbung::neu(sr); 2],
            verzerrer: Verzerrer::neu(sr),
            limiter: Limiter::neu(sr),
            limiter_lief: false,
        };
        k.ableiten();
        k.einrasten();
        k
    }

    /// Pegelminderung der Kompression im letzten gerechneten Sample, dB ≥ 0 (für Messungen).
    pub fn pegelminderung_db(&self) -> f64 {
        self.gr_angewandt
    }

    /// Aus den Soll-Einstellungen alle Ziele und Koeffizienten ableiten. Keine Reservierung.
    fn ableiten(&mut self) {
        self.geaendert = false;
        let EigenGeraet::Kompressor(e) = &self.ziel else { return };
        let sr = self.abtastrate;
        let s = Schaltung::von(e.typ);
        if e.typ != self.typ {
            self.typ = e.typ;
            self.typ_gewechselt = true;
        }
        // Pegel
        self.ein.ziel(e.eingang_db);
        self.makeup.ziel(e.makeup_db + auto_gain_db(e));
        self.aus.ziel(e.ausgang_db);
        self.mix.ziel(e.mix.clamp(0.0, 1.0));
        self.lim_schwelle.ziel(e.limiter_schwelle_db);
        self.lim_an.ziel(if e.limiter { 1.0 } else { 0.0 });
        // Kennlinie
        let k = Kennlinie::aus(e);
        self.k_schwelle.ziel(k.schwelle);
        self.k_steigung.ziel(k.steigung);
        self.k_knie.ziel(k.knie);
        self.k_grenze.ziel(k.grenze);
        self.k_weich.ziel(k.weich);
        // Färbung (H2 + H3 + H5 + Bass-Fluss + Eingangspegel-Einfluss)
        self.f_h2_grund.ziel(s.klirr.h2_grund);
        self.f_h2_fest.ziel(s.klirr.h2_fest);
        self.f_h2_je_db.ziel(s.klirr.h2_je_db);
        self.f_h2_max.ziel(s.klirr.h2_max);
        self.f_h3_grund.ziel(s.klirr.h3_grund);
        self.f_fest.ziel(s.klirr.fest);
        self.f_je_db.ziel(s.klirr.je_db);
        self.f_einsatz.ziel(s.klirr.einsatz_je_db);
        self.f_h5.ziel(s.klirr.h5);
        self.f_max.ziel(s.klirr.max);
        self.f_pegel.ziel(s.klirr.pegel_einfluss);
        if s.klirr.aktiv() {
            for f in &mut self.faerbung {
                f.konfigurieren(s.klirr.fluss_hz, s.klirr.fluss_db, s.klirr.hoehen_daempfung_hz);
            }
        }
        // Detektor
        self.verknuepfung = match e.erkennung {
            Erkennung::Max => Verknuepfung::Max,
            Erkennung::Summe => Verknuepfung::Summe,
        };
        let rms_s = s.rms_s(e.messart == Messart::Rms);
        self.rms = rms_s.is_some();
        self.spitze_anteil = s.spitze_anteil.clamp(0.0, 1.0);
        self.a_rms = koeff(rms_s.unwrap_or(s.mittel_ms.max(0.1) / 1000.0), 2.0 * sr);
        self.automatik = matches!(s.zeiten, Zeiten::Automatik);
        self.opto_modus = matches!(s.release, ReleaseArt::OptoZelle { .. });
        self.pumpen_modus = matches!(s.release, ReleaseArt::Pumpen { .. });
        self.rueck = s.topologie == Topologie::Rueckwaerts;
        // Zeiten & typ-spezifisches Auto-Release (OSY-72 P1)
        let (tau_a, tau_r) = s.zeiten_s(e.attack_ms, e.release_ms);
        let auto_aktiv = e.auto_release && regler_verfuegbar(e.typ, komp_param::AUTO_RELEASE);
        let tau_a_wirksam = if self.rueck { tau_a * (1.0 - k.steigung) } else { tau_a };
        let form = match s.release {
            ReleaseArt::Standard(basis) => {
                if auto_aktiv {
                    s.auto_release
                } else {
                    basis
                }
            }
            ReleaseArt::OptoZelle { .. } => ReleaseForm::EINFACH,
            ReleaseArt::Pumpen { faktor, auto_faktor } => {
                let fak = if auto_aktiv { auto_faktor } else { faktor };
                self.pumpen_dauer_s = (tau_r * fak).max(0.005);
                ReleaseForm::EINFACH
            }
        };
        let uebergang_ms = (e.release_ms * form.uebergang).clamp(form.uebergang_ms.0, form.uebergang_ms.1);
        self.halten = (s.halten_ms.min(HALTEN_MAX_S * 1000.0) / 1000.0 * sr).round() as usize;
        self.verzweigt = s.verzweigt;
        self.haltezeit.fenster(self.halten.max(1));
        self.a_attack = koeff(tau_a, sr);
        self.zeit = ZweiStufenZeit {
            attack: 0.0,
            release_schnell: koeff(if s.verzweigt { tau_r * form.schnell } else { release_entkoppelt(tau_r * form.schnell, tau_a_wirksam) }, sr),
            uebergang: koeff(uebergang_ms / 1000.0, sr),
            release_langsam: koeff(tau_r * form.langsam, sr),
            anteil: form.anteil,
        };
        if self.opto_modus {
            self.opto_zeit = OptoZelleZeit::aus_zeiten(tau_a_wirksam, tau_r, auto_aktiv, sr);
            if let ReleaseArt::OptoZelle { gedaechtnis: false } = s.release {
                // nur der schnelle, exponentielle Zweig (keine tiefen Haftstellen)
                self.opto_zeit.anteil_langsam = 0.0;
            }
        }
        // Sidechain, Detektor-Voicing & Signalweg-Voicing
        self.filter.einstellen(e.sc_filter || e.abhoeren, e.sc_filter_typ, e.sc_frequenz, e.sc_q, e.sc_gain_db);
        self.abhoeren.ziel(if e.abhoeren { 1.0 } else { 0.0 });
        self.detektor_voicing.einstellen(s.detektor_voicing);
        self.signal_voicing.einstellen(s.signal_voicing);
        self.verzerrer.einstellen(e.verzerrung);
    }

    #[inline(always)]
    fn kennlinie(&mut self) -> Kennlinie {
        Kennlinie {
            schwelle: self.k_schwelle.weiter(),
            steigung: self.k_steigung.weiter(),
            knie: self.k_knie.weiter(),
            grenze: self.k_grenze.weiter(),
            weich: self.k_weich.weiter(),
        }
    }
}

impl Geraet for Kompressor {
    fn parameter(&mut self, id: u32, wert: f64) {
        if self.ziel.wert(id).is_some_and(|alt| alt.to_bits() != wert.to_bits()) && self.ziel.setzen(id, wert) {
            self.geaendert = true;
        }
    }

    fn einrasten(&mut self) {
        if self.geaendert {
            self.ableiten();
        }
        self.ein.einrasten();
        self.makeup.einrasten();
        self.aus.einrasten();
        for g in [
            &mut self.mix,
            &mut self.lim_schwelle,
            &mut self.lim_an,
            &mut self.k_schwelle,
            &mut self.k_steigung,
            &mut self.k_knie,
            &mut self.k_grenze,
            &mut self.k_weich,
            &mut self.f_h2_grund,
            &mut self.f_h2_fest,
            &mut self.f_h2_je_db,
            &mut self.f_h2_max,
            &mut self.f_h3_grund,
            &mut self.f_fest,
            &mut self.f_je_db,
            &mut self.f_einsatz,
            &mut self.f_h5,
            &mut self.f_max,
            &mut self.f_pegel,
            &mut self.abhoeren,
        ] {
            g.einrasten();
        }
        self.filter.einrasten();
        self.detektor_voicing.einrasten();
        self.signal_voicing.einrasten();
        self.verzerrer.einrasten();
        self.typ_gewechselt = false;
        self.versatz = 0.0;
    }

    fn prozess(&mut self, l: &mut [f32], r: &mut [f32], sidechain: Option<[&[f32]; 2]>, anzeige: &Anzeige) {
        let _denormal = crate::bausteine::denormal::Schutz::an();
        if self.geaendert {
            self.ableiten();
        }
        let n = l.len().min(r.len());
        let sidechain = sidechain.filter(|[a, b]| a.len() >= n && b.len() >= n);
        let (mut gr_max, mut pegel_max, mut limiter_aktiv) = (0.0f64, -200.0f64, false);
        let mut pos = 0;
        while pos < n {
            let m = (n - pos).min(self.xl.len());
            for k in 0..m {
                let g_ein = self.ein.weiter();
                let sl = l[pos + k];
                let sr = r[pos + k];
                self.xl[k] = if sl.is_finite() { sl as f64 * g_ein } else { 0.0 };
                self.xr[k] = if sr.is_finite() { sr as f64 * g_ein } else { 0.0 };
            }
            match sidechain {
                Some([a, b]) => {
                    for k in 0..m {
                        let sa = a[pos + k];
                        let sb = b[pos + k];
                        self.dl[k] = if sa.is_finite() { sa as f64 } else { 0.0 };
                        self.dr[k] = if sb.is_finite() { sb as f64 } else { 0.0 };
                    }
                }
                None => {
                    self.dl[..m].copy_from_slice(&self.xl[..m]);
                    self.dr[..m].copy_from_slice(&self.xr[..m]);
                }
            }
            if self.filter.aktiv() {
                self.filter.prozess(&mut self.dl[..m], &mut self.dr[..m]);
            }
            let det_v = self.detektor_voicing.aktiv();
            if det_v {
                self.bl[..m].copy_from_slice(&self.dl[..m]);
                self.br[..m].copy_from_slice(&self.dr[..m]);
                self.detektor_voicing.prozess(&mut self.bl[..m], &mut self.br[..m]);
            }

            // Durchgang 1: Detektor, Kennlinie, Ballistik & Pegelregelung
            for k in 0..m {
                let (xl, xr) = (self.xl[k], self.xr[k]);
                let (dl, dr) = if det_v { (self.bl[k], self.br[k]) } else { (self.dl[k], self.dr[k]) };

                let pegel = if self.rms {
                    if self.spitze_lief {
                        self.spitze_lief = false;
                        self.spitze.zuruecksetzen();
                    }
                    let (a, b) = (self.hoch_rms[0].schritt(dl), self.hoch_rms[1].schritt(dr));
                    self.mittel.schritt(leistung(a[0], b[0], self.verknuepfung), self.a_rms);
                    db_leistung(self.mittel.schritt(leistung(a[1], b[1], self.verknuepfung), self.a_rms))
                } else {
                    if !self.spitze_lief {
                        self.spitze_lief = true;
                        self.spitze_halt.zuruecksetzen();
                        if self.spitze_anteil >= 1.0 {
                            self.hoch_rms[0].zuruecksetzen();
                            self.hoch_rms[1].zuruecksetzen();
                        }
                    }
                    let sp = self.spitze.schritt(dl, dr, self.verknuepfung);
                    if self.spitze_anteil < 1.0 {
                        // 2×-Überabtastung im RMS-Anteil + 0,6-ms-Spitzenhalter gegen Schwebungs-Aliasing
                        let (a, b) = (self.hoch_rms[0].schritt(dl), self.hoch_rms[1].schritt(dr));
                        self.mittel.schritt(leistung(a[0], b[0], self.verknuepfung), self.a_rms);
                        let rms_p = self.mittel.schritt(leistung(a[1], b[1], self.verknuepfung), self.a_rms);
                        let sp_h = self.spitze_halt.schritt(sp);
                        db_leistung(self.spitze_anteil * sp_h * sp_h + (1.0 - self.spitze_anteil) * rms_p)
                    } else {
                        let p = leistung(dl, dr, self.verknuepfung);
                        self.mittel.schritt(p, self.a_rms);
                        self.mittel.schritt(p, self.a_rms);
                        db(sp)
                    }
                };
                pegel_max = pegel_max.max(pegel);

                let kl = self.kennlinie();
                let soll = kl.roh(pegel);
                if self.automatik {
                    self.gr = soll;
                    self.halter.schnell = soll;
                    self.halter.langsam = 0.0;
                    self.opto.zuruecksetzen();
                } else if self.opto_modus {
                    // Physikalische T4B-Optozelle (50/50 + Gedächtnis + S-Attack; Feedback-Skalierung
                    // steckt in `self.opto_zeit` → 0 dB Überschwingen, volle Ratio-Abhängigkeit)
                    let soll = if self.halten > 1 { self.haltezeit.schritt(soll) } else { soll };
                    self.gr = self.opto.schritt(soll, &self.opto_zeit);
                    self.halter.schnell = self.gr;
                    self.halter.langsam = 0.0;
                    self.pumpen_wert = self.gr;
                    self.pumpen_spitze = self.gr;
                    self.pumpen_geschw = 0.0;
                } else if self.pumpen_modus {
                    // Konkaves, beschleunigendes Release `1 − (t / T)²` (Stil „Pumpen“, OSY-62):
                    // hält kurz oben und zieht dann spürbar hoch, danach Attack-Glättung.
                    let soll = if self.halten > 1 { self.haltezeit.schritt(soll) } else { soll };
                    if soll >= self.pumpen_wert {
                        self.pumpen_wert = soll;
                        self.pumpen_spitze = soll;
                        self.pumpen_geschw = 0.0;
                    } else {
                        let dt = 1.0 / self.abtastrate;
                        let t = self.pumpen_dauer_s;
                        self.pumpen_geschw += (2.0 * self.pumpen_spitze / (t * t)) * dt;
                        self.pumpen_wert = (self.pumpen_wert - self.pumpen_geschw * dt).max(soll);
                        if self.pumpen_wert <= soll {
                            self.pumpen_spitze = self.pumpen_wert;
                            self.pumpen_geschw = 0.0;
                        }
                        if self.pumpen_wert < RUHE {
                            self.pumpen_wert = 0.0;
                            self.pumpen_spitze = 0.0;
                            self.pumpen_geschw = 0.0;
                        }
                    }
                    self.gr = self.pumpen_wert + self.a_attack * (self.gr - self.pumpen_wert);
                    if self.gr < RUHE {
                        self.gr = 0.0;
                    }
                    self.halter.schnell = self.gr;
                    self.halter.langsam = 0.0;
                    self.opto.el = self.gr;
                    self.opto.schnell = self.gr;
                    self.opto.langsam = 0.0;
                } else {
                    let soll = if self.halten > 1 { self.haltezeit.schritt(soll) } else { soll };
                    let gehalten = self.halter.schritt(soll, &self.zeit);
                    if self.rueck {
                        let e = if gehalten > 0.0 { kl.rueck(kl.pegel_zu(gehalten) - self.gr) } else { 0.0 };
                        let beta = (1.0 - self.a_attack).min(1.0 - kl.steigung);
                        self.gr += beta * (e - self.gr);
                    } else if self.verzweigt && gehalten <= self.gr {
                        // verzweigt: das Release folgt allein dem Halter
                        self.gr = gehalten;
                    } else {
                        self.gr = gehalten + self.a_attack * (self.gr - gehalten);
                    }
                    if self.gr < RUHE {
                        self.gr = 0.0;
                    }
                    self.opto.el = self.gr;
                    self.opto.schnell = self.gr;
                    self.opto.langsam = 0.0;
                    self.pumpen_wert = self.gr;
                    self.pumpen_spitze = self.gr;
                    self.pumpen_geschw = 0.0;
                }

                let mut gr = kl.begrenzt(self.gr);
                if self.typ_gewechselt {
                    self.typ_gewechselt = false;
                    let schritte = (BLENDE_S * self.abtastrate).max(1.0);
                    self.versatz = self.gr_angewandt - gr;
                    self.versatz_schritt = self.versatz / schritte;
                }
                if self.versatz != 0.0 {
                    gr += self.versatz;
                    let neu = self.versatz - self.versatz_schritt;
                    self.versatz = if neu * self.versatz <= 0.0 { 0.0 } else { neu };
                }
                let gr = gr.max(0.0);
                self.gr_angewandt = gr;
                gr_max = gr_max.max(gr);
                self.gr_puffer[k] = gr;
                let faktor = if gr > 1.0e-6 { linear(-gr) } else { 1.0 };
                self.cl[k] = xl * faktor;
                self.cr[k] = xr * faktor;
            }

            // Durchgang 2: Subtiles Signalweg-Voicing (ruht bei `DURCHLASS`)
            if self.signal_voicing.aktiv() {
                self.signal_voicing.prozess(&mut self.cl[..m], &mut self.cr[..m]);
            }

            // Durchgang 3: Färbung (H2+H3+H5), Make-up, Verzerrung, Mix, Limiter, Ausgang
            for k in 0..m {
                let i = pos + k;
                let (xl, xr) = (self.xl[k], self.xr[k]);
                let (hoer_l, hoer_r) = (self.dl[k], self.dr[k]);
                let (mut cl, mut cr) = (self.cl[k], self.cr[k]);
                let gr = self.gr_puffer[k];

                self.gr_traege = gr + self.a_traege * (self.gr_traege - gr);
                let h2_grund = self.f_h2_grund.weiter();
                let h2_fest = self.f_h2_fest.weiter();
                let h2_je_db = self.f_h2_je_db.weiter();
                let h2_max = self.f_h2_max.weiter();
                let h3_grund = self.f_h3_grund.weiter();
                let fest = self.f_fest.weiter();
                let je_db = self.f_je_db.weiter();
                let einsatz = self.f_einsatz.weiter();
                let h5_ant = self.f_h5.weiter();
                let h3_max = self.f_max.weiter();
                let pegel_e = self.f_pegel.weiter();

                if h2_max > 0.0 || h3_max > 0.0 || self.faerbung[0].laeuft() {
                    let h2 = (h2_grund + h2_fest * gr.min(1.0) + h2_je_db * gr).min(h2_max);
                    let h3 = (h3_grund + fest * gr.min(1.0) + je_db * gr + einsatz * (gr - self.gr_traege).max(0.0)).min(h3_max);
                    let param = RoehrenParam { h2, h3, h5: h3 * h5_ant, pegel_einfluss: pegel_e };
                    cl += self.faerbung[0].schritt(cl, param);
                    cr += self.faerbung[1].schritt(cr, param);
                }

                let g_makeup = self.makeup.weiter();
                cl *= g_makeup;
                cr *= g_makeup;

                let mix = self.mix.weiter();
                let (mut tl, mut tr) = (xl, xr);
                if self.verzerrer.aktiv() {
                    let ([a, b], [c, d]) = self.verzerrer.schritt([cl, cr], [tl, tr], mix < 1.0);
                    (cl, cr, tl, tr) = (a, b, c, d);
                }
                let (mut ml, mut mr) = (cl * mix + tl * (1.0 - mix), cr * mix + tr * (1.0 - mix));

                let lim_an = self.lim_an.weiter();
                let lim_schwelle = self.lim_schwelle.weiter();
                if lim_an > 0.0 {
                    let (g, lgr) = self.limiter.schritt(ml, mr, lim_schwelle);
                    if lgr > 0.0 {
                        let g = if lim_an < 1.0 { 1.0 + lim_an * (g - 1.0) } else { g };
                        ml *= g;
                        mr *= g;
                        limiter_aktiv |= lgr > 0.01;
                    }
                    self.limiter_lief = true;
                } else if self.limiter_lief {
                    self.limiter_lief = false;
                    self.limiter.zuruecksetzen();
                }

                let g_aus = self.aus.weiter();
                let (mut al, mut ar) = (ml * g_aus, mr * g_aus);
                let abhoeren = self.abhoeren.weiter();
                if abhoeren > 0.0 {
                    al += abhoeren * (hoer_l * g_aus - al);
                    ar += abhoeren * (hoer_r * g_aus - ar);
                }
                l[i] = al as f32;
                r[i] = ar as f32;
            }
            pos += m;
        }

        // Pflege je Block
        self.spitze.beruhigen();
        self.hoch_rms[0].beruhigen();
        self.hoch_rms[1].beruhigen();
        self.verzerrer.beruhigen();
        self.limiter.beruhigen();
        self.signal_voicing.beruhigen();
        for f in &mut self.faerbung {
            f.beruhigen();
        }
        let aus_sauber = l[..n].iter().all(|x| x.is_finite()) && r[..n].iter().all(|x| x.is_finite());
        if !(aus_sauber && self.gr.is_finite() && self.gr_angewandt.is_finite() && self.mittel.leistung().is_finite()) {
            self.zuruecksetzen();
            l[..n].fill(0.0);
            r[..n].fill(0.0);
            gr_max = 0.0;
        }
        anzeige.minderung_db.setzen(self.gr_angewandt as f32);
        anzeige.minderung_max_db.anheben(gr_max as f32);
        if n > 0 {
            anzeige.detektor_db.setzen(pegel_max as f32);
        }
        if limiter_aktiv {
            anzeige.limiter_aktiv.store(true, Ordering::Relaxed);
        }
    }

    fn zuruecksetzen(&mut self) {
        self.mittel.zuruecksetzen();
        self.spitze.zuruecksetzen();
        self.spitze_halt.zuruecksetzen();
        self.spitze_lief = false;
        self.hoch_rms[0].zuruecksetzen();
        self.hoch_rms[1].zuruecksetzen();
        self.halter.zuruecksetzen();
        self.opto.zuruecksetzen();
        self.pumpen_wert = 0.0;
        self.pumpen_spitze = 0.0;
        self.pumpen_geschw = 0.0;
        self.haltezeit.zuruecksetzen();
        self.gr = 0.0;
        self.gr_traege = 0.0;
        self.gr_angewandt = 0.0;
        self.versatz = 0.0;
        self.typ_gewechselt = false;
        self.filter.zuruecksetzen();
        self.detektor_voicing.zuruecksetzen();
        self.signal_voicing.zuruecksetzen();
        for f in &mut self.faerbung {
            f.zuruecksetzen();
        }
        self.verzerrer.zuruecksetzen();
        self.limiter.zuruecksetzen();
        self.limiter_lief = false;
    }

    fn latenz(&self) -> usize {
        0
    }
}
