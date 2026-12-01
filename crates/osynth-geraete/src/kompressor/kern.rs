//! Rechenkern des Kompressors: der Signalweg je Sample.
//!
//! ```text
//! Eingang ─ Eingangspegel ─┬───────────────── × Faktor ─ Färbung ─ Make-up/Auto Gain ─ Verzerrung ─┐
//!                          │                      ▲                                                │
//!                          │ (oder ext. Sidechain)│                                                ▼
//!                          ├─ SC-Filter ─ Bass ─ Detektor ─ Kennlinie ─ Ballistik           Mix ─ Limiter ─ Ausgangspegel ─ Ausgang
//!                          │      └──────────────── Abhören ───────────────────────────────────────────────────────▲
//!                          └─ trocken (durch den linearen Zwilling der Verzerrung) ─────────▲
//! ```
//!
//! Reihenfolge: Make-up vor Verzerrung und Mix, Ausgangspegel nach allem ist belegt bzw. von
//! Dritten gemessen (Recherche 1.3). Verzerrung → Mix → Limiter untereinander ist eine
//! **Annahme**. Weitere Annahmen dieses Kerns:
//!
//! * Der trockene Weg des Mix liegt hinter dem Eingangspegel.
//! * Der Eingangspegel wirkt nicht auf die externe Sidechain.
//! * Mix ist eine lineare Überblendung.
//! * Die Bassgewichtung der Typen sitzt hinter dem Sidechain-Filter und ist beim Abhören
//!   nicht zu hören. Abhören schaltet das Filter ein und läuft durch den Ausgangspegel, nicht
//!   durch Limiter und Mix.
//! * Feedback-Typen mit externer Sidechain regeln auf den um die eigene Pegelminderung
//!   gesenkten Sidechain-Pegel (wie ein Spiegel-VCA in der Sidechain).
//!
//! ## Regelung
//! Log-Domäne nach Giannoulis, Massberg, Reiss: Pegel → Kennlinie → Pegelminderung in dB →
//! Ballistik → Faktor. Die Ballistik ist für alle Typen mit Zeitreglern ein Spitzenwerthalter
//! mit Release (ein- oder zweistufig) und dahinter das Attack-Glied („geglättet entkoppelt“,
//! GMR12 Gl. 17). Bei den Feedback-Typen ist das Attack-Glied die Schleife
//! `GR += β · (rueck(x − GR) − GR)`: Sie hat dieselbe Ruhelage wie die Vorwärts-Kennlinie,
//! regelt aber umso schneller ein, je höher Ratio und Pegelsprung sind.
//!
//! ## Sauberkeit
//! Das Nutzsignal wird nur mit Faktoren multipliziert. Ohne Pegelminderung, Färbung,
//! Verzerrung und Limiter ist der Ausgang Bit für Bit der Eingang. Intern wird in `f64`
//! gerechnet.
use super::faerbung::Faerbung;
use super::kennlinie::{Kennlinie, auto_gain_db};
use super::limiter::Limiter;
use super::naht::{Gleiter, PegelGleiter, SeitenFilter, Tiefenregal};
use super::schaltung::{AUTO_RELEASE, Schaltung, Topologie, Zeiten, regler_verfuegbar};
use super::verzerrung::Verzerrer;
use crate::bausteine::huellkurve::{
    GleitMaximum, Leistungsmittel, RUHE, Verknuepfung, WahreSpitze, ZweiStufen, ZweiStufenZeit, db, db_leistung, koeff, leistung, linear, release_entkoppelt,
};
use crate::bausteine::ueberabtastung::{Halbband, Hoch2};
use crate::{Anzeige, Geraet};
use osynth_modell::{EigenArt, EigenGeraet, Erkennung, KompTyp, Messart, komp_param};
use std::sync::atomic::Ordering;

/// Dauer einer Parameterfahrt (Pegel, Kennlinie, Mix)
const GLEIT_S: f64 = 0.020;
/// Dauer der Blenden (Abhören, Filter an/aus, Limiter an/aus, Typwechsel)
const BLENDE_S: f64 = 0.010;
/// Größte Haltezeit, für die reserviert wird
const HALTEN_MAX_S: f64 = 0.050;
/// Zeitkonstante des trägen Mittels der Pegelminderung (für die Färbung „beim Einsetzen“)
const TRAEGE_S: f64 = 0.3;

pub struct Kompressor {
    abtastrate: f64,
    /// Soll-Einstellungen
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
    f_fest: Gleiter,
    f_je_db: Gleiter,
    f_einsatz: Gleiter,
    f_h5: Gleiter,
    f_max: Gleiter,
    abhoeren: Gleiter,

    // sofort wirkende Größen
    verknuepfung: Verknuepfung,
    rms: bool,
    a_rms: f64,
    automatik: bool,
    rueck: bool,
    a_attack: f64,
    zeit: ZweiStufenZeit,
    /// Haltezeit in Samples (höchstens 1 = keine)
    halten: usize,
    a_traege: f64,

    // Zustand
    mittel: Leistungsmittel,
    /// Spitzenwert-Detektor, der auch zwischen den Samples misst
    spitze: WahreSpitze,
    spitze_lief: bool,
    /// Aufwärtstaster für den RMS-Detektor
    hoch_rms: [Hoch2; 2],
    halter: ZweiStufen,
    haltezeit: GleitMaximum,
    /// Pegelminderung der Regelung in dB (vor der Reduktionsgrenze)
    gr: f64,
    gr_traege: f64,
    /// zuletzt angewandte Pegelminderung in dB
    gr_angewandt: f64,
    /// Rest der Überblendung nach einem Typwechsel (dB, läuft linear auf 0)
    versatz: f64,
    versatz_schritt: f64,
    typ_gewechselt: bool,
    filter: SeitenFilter,
    bass: Tiefenregal,
    /// Arbeitspuffer je Teilblock: Signal hinter dem Eingangspegel, Detektorsignal hinter dem
    /// Sidechain-Filter, Detektorsignal hinter der Bassgewichtung
    xl: Box<[f64]>,
    xr: Box<[f64]>,
    dl: Box<[f64]>,
    dr: Box<[f64]>,
    bl: Box<[f64]>,
    br: Box<[f64]>,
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
        let mut k = Kompressor {
            abtastrate: sr,
            ziel: EigenArt::Kompressor.standard(),
            geaendert: true,
            typ: KompTyp::Digital,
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
            f_fest: g(0.0),
            f_je_db: g(0.0),
            f_einsatz: g(0.0),
            f_h5: g(0.0),
            f_max: g(0.0),
            abhoeren: b(0.0),
            verknuepfung: Verknuepfung::Max,
            rms: false,
            a_rms: 0.0,
            automatik: false,
            rueck: false,
            a_attack: 0.0,
            zeit: ZweiStufenZeit { attack: 0.0, release_schnell: 0.0, uebergang: 0.0, release_langsam: 0.0, anteil: 0.0 },
            halten: 0,
            a_traege: koeff(TRAEGE_S, sr),
            mittel: Leistungsmittel::default(),
            spitze: WahreSpitze::neu(),
            spitze_lief: false,
            hoch_rms: [Hoch2::neu(Halbband::stufe1()); 2],
            halter: ZweiStufen::default(),
            haltezeit: GleitMaximum::neu((HALTEN_MAX_S * sr) as usize),
            gr: 0.0,
            gr_traege: 0.0,
            gr_angewandt: 0.0,
            versatz: 0.0,
            versatz_schritt: 0.0,
            typ_gewechselt: false,
            filter: SeitenFilter::neu(sr),
            bass: Tiefenregal::neu(sr),
            xl: puffer(),
            xr: puffer(),
            dl: puffer(),
            dr: puffer(),
            bl: puffer(),
            br: puffer(),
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
        // Färbung
        self.f_fest.ziel(s.klirr.fest);
        self.f_je_db.ziel(s.klirr.je_db);
        self.f_einsatz.ziel(s.klirr.einsatz_je_db);
        self.f_h5.ziel(s.klirr.h5);
        self.f_max.ziel(s.klirr.max);
        // Detektor
        self.verknuepfung = match e.erkennung {
            Erkennung::Max => Verknuepfung::Max,
            Erkennung::Summe => Verknuepfung::Summe,
        };
        let rms_s = s.rms_s(e.messart == Messart::Rms);
        self.rms = rms_s.is_some();
        // das Leistungsmittel rechnet bei doppelter Rate (siehe `prozess`)
        self.a_rms = koeff(rms_s.unwrap_or(0.020), 2.0 * sr);
        self.automatik = matches!(s.zeiten, Zeiten::Automatik);
        self.rueck = s.topologie == Topologie::Rueckwaerts;
        // Zeiten
        let (tau_a, tau_r) = s.zeiten_s(e.attack_ms, e.release_ms);
        let form = if e.auto_release && regler_verfuegbar(e.typ, komp_param::AUTO_RELEASE) { AUTO_RELEASE } else { s.release };
        // Bei Feedback ist der wirksame Attack um die Schleifenverstärkung kürzer.
        let tau_a_wirksam = if self.rueck { tau_a * (1.0 - k.steigung) } else { tau_a };
        let uebergang_ms = (e.release_ms * form.uebergang).clamp(form.uebergang_ms.0, form.uebergang_ms.1);
        self.halten = (s.halten_ms.min(HALTEN_MAX_S * 1000.0) / 1000.0 * sr).round() as usize;
        self.haltezeit.fenster(self.halten.max(1));
        self.a_attack = koeff(tau_a, sr);
        self.zeit = ZweiStufenZeit {
            attack: 0.0,
            // der Halter bekommt tau_r − tau_a, damit die gemessene Release-Zeit stimmt (GMR13)
            release_schnell: koeff(release_entkoppelt(tau_r * form.schnell, tau_a_wirksam), sr),
            uebergang: koeff(uebergang_ms / 1000.0, sr),
            release_langsam: koeff(tau_r * form.langsam, sr),
            anteil: form.anteil,
        };
        // Sidechain
        // Abhören schaltet das Filter mit ein (Annahme nach dem Menü „Off, Listen, On“ älterer
        // Fassungen des Vorbilds)
        self.filter.einstellen(e.sc_filter || e.abhoeren, e.sc_filter_typ, e.sc_frequenz, e.sc_q, e.sc_gain_db);
        self.abhoeren.ziel(if e.abhoeren { 1.0 } else { 0.0 });
        self.bass.einstellen(s.bass.hz, s.bass.db);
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

/// Liegt der ganze Block unter −300 dB?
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
            &mut self.f_fest,
            &mut self.f_je_db,
            &mut self.f_einsatz,
            &mut self.f_h5,
            &mut self.f_max,
            &mut self.abhoeren,
        ] {
            g.einrasten();
        }
        self.filter.einrasten();
        self.bass.einrasten();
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
            // Teilblock: erst Eingangspegel und Detektorsignal für den ganzen Teilblock
            // (die Filter der Sidechain rechnen blockweise), dann die Regelung je Sample
            let m = (n - pos).min(self.xl.len());
            for k in 0..m {
                let g_ein = self.ein.weiter();
                let sl = l[pos + k];
                let sr = r[pos + k];
                // K5: Einseitiges NaN/Inf am Eingang abfangen, bevor IIR-Zustände vergiftet werden
                self.xl[k] = if sl.is_finite() { sl as f64 * g_ein } else { 0.0 };
                self.xr[k] = if sr.is_finite() { sr as f64 * g_ein } else { 0.0 };
            }
            // Detektorsignal: eigenes Signal oder externe Sidechain, dann das Sidechain-Filter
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
            // W6a: Kein still()-Reset der Sidechain-Filter mehr (ein HPF mit DC-Anteil am Eingang
            // hat Ausgang < 1e-15 bei aktivem Integrator; Reset erzeugte periodisches Pumpen und
            // brach die Blockgrößen-Invarianz). Denormals verhindert `denormal::Schutz::an()`.
            if self.filter.aktiv() {
                self.filter.prozess(&mut self.dl[..m], &mut self.dr[..m]);
            }
            // Bassgewichtung des Typs (nur für den Detektor, nicht fürs Abhören)
            let bass = self.bass.aktiv();
            if bass {
                self.bl[..m].copy_from_slice(&self.dl[..m]);
                self.br[..m].copy_from_slice(&self.dr[..m]);
                self.bass.prozess(&mut self.bl[..m], &mut self.br[..m]);
            }
            for k in 0..m {
            let i = pos + k;
            let (xl, xr) = (self.xl[k], self.xr[k]);
            let (hoer_l, hoer_r) = (self.dl[k], self.dr[k]);
            let (dl, dr) = if bass { (self.bl[k], self.br[k]) } else { (hoer_l, hoer_r) };

            // Pegel am Detektor
            let pegel = if self.rms {
                if self.spitze_lief {
                    self.spitze_lief = false;
                    self.spitze.zuruecksetzen();
                }
                // Leistungsmittel bei doppelter Rate: Das Quadrat eines Tons über einem
                // Viertel der Abtastrate läge sonst über der halben Abtastrate und fiele als
                // Schwebung in die Pegelminderung zurück.
                let (a, b) = (self.hoch_rms[0].schritt(dl), self.hoch_rms[1].schritt(dr));
                self.mittel.schritt(leistung(a[0], b[0], self.verknuepfung), self.a_rms);
                db_leistung(self.mittel.schritt(leistung(a[1], b[1], self.verknuepfung), self.a_rms))
            } else {
                if !self.spitze_lief {
                    self.spitze_lief = true;
                    self.hoch_rms[0].zuruecksetzen();
                    self.hoch_rms[1].zuruecksetzen();
                }
                // das Leistungsmittel läuft mit, damit ein Wechsel der Messart nicht springt
                let p = leistung(dl, dr, self.verknuepfung);
                self.mittel.schritt(p, self.a_rms);
                self.mittel.schritt(p, self.a_rms);
                db(self.spitze.schritt(dl, dr, self.verknuepfung))
            };
            pegel_max = pegel_max.max(pegel);

            // Kennlinie und Ballistik (alles in dB)
            let k = self.kennlinie();
            let soll = k.roh(pegel);
            if self.automatik {
                // der RMS-Detektor ist die ganze Ballistik
                self.gr = soll;
                self.halter.schnell = soll;
                self.halter.langsam = 0.0;
            } else {
                // Haltezeit (nur Typen, die eine haben): gleitendes Maximum der Soll-Minderung
                let soll = if self.halten > 1 { self.haltezeit.schritt(soll) } else { soll };
                let gehalten = self.halter.schritt(soll, &self.zeit);
                if self.rueck {
                    let e = if gehalten > 0.0 { k.rueck(k.pegel_zu(gehalten) - self.gr) } else { 0.0 };
                    // β höchstens 1 − Steigung: dann regelt die Schleife in einem Schritt ein,
                    // ohne zu überschwingen
                    let beta = (1.0 - self.a_attack).min(1.0 - k.steigung);
                    self.gr += beta * (e - self.gr);
                } else {
                    self.gr = gehalten + self.a_attack * (self.gr - gehalten);
                }
                if self.gr < RUHE {
                    self.gr = 0.0;
                }
            }
            let mut gr = k.begrenzt(self.gr);
            if self.typ_gewechselt {
                // Typwechsel: von der zuletzt angewandten Pegelminderung aus überblenden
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
            // unter einem Millionstel dB gilt der Faktor als genau 1 (der Sprung liegt bei
            // −139 dB): So ist der Ausgang nach dem Release wieder Bit für Bit der Eingang
            let faktor = if gr > 1.0e-6 { linear(-gr) } else { 1.0 };
            let (mut cl, mut cr) = (xl * faktor, xr * faktor);

            // Färbung des Typs
            self.gr_traege = gr + self.a_traege * (self.gr_traege - gr);
            let f_max = self.f_max.weiter();
            let (fest, je_db, einsatz, h5) = (self.f_fest.weiter(), self.f_je_db.weiter(), self.f_einsatz.weiter(), self.f_h5.weiter());
            if f_max > 0.0 || self.faerbung[0].laeuft() {
                let h3 = (fest * gr.min(1.0) + je_db * gr + einsatz * (gr - self.gr_traege).max(0.0)).min(f_max);
                cl += self.faerbung[0].schritt(cl, h3, h3 * h5);
                cr += self.faerbung[1].schritt(cr, h3, h3 * h5);
            }

            // Make-up und Auto Gain
            let g_makeup = self.makeup.weiter();
            cl *= g_makeup;
            cr *= g_makeup;

            // Verzerrung, Mix
            let mix = self.mix.weiter();
            let (mut tl, mut tr) = (xl, xr);
            if self.verzerrer.aktiv() {
                let ([a, b], [c, d]) = self.verzerrer.schritt([cl, cr], [tl, tr], mix < 1.0);
                (cl, cr, tl, tr) = (a, b, c, d);
            }
            let (mut ml, mut mr) = (cl * mix + tl * (1.0 - mix), cr * mix + tr * (1.0 - mix));

            // Limiter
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

            // Ausgangspegel, Abhören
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

        // Pflege je Block: Reste löschen, kaputte Zustände (NaN am Eingang) auffangen
        self.spitze.beruhigen();
        self.hoch_rms[0].beruhigen();
        self.hoch_rms[1].beruhigen();
        self.verzerrer.beruhigen();
        self.limiter.beruhigen();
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
        self.spitze_lief = false;
        self.hoch_rms[0].zuruecksetzen();
        self.hoch_rms[1].zuruecksetzen();
        self.halter.zuruecksetzen();
        self.haltezeit.zuruecksetzen();
        self.gr = 0.0;
        self.gr_traege = 0.0;
        self.gr_angewandt = 0.0;
        self.versatz = 0.0;
        self.typ_gewechselt = false;
        self.filter.zuruecksetzen();
        self.bass.zuruecksetzen();
        for f in &mut self.faerbung {
            f.zuruecksetzen();
        }
        self.verzerrer.zuruecksetzen();
        self.limiter.zuruecksetzen();
        self.limiter_lief = false;
    }

    /// Der Kompressor meldet in jeder Einstellung 0 Samples Latenz (keine Vorausschau, das
    /// Nutzsignal läuft durch keine verzögernde Stufe; zur Laufzeit der Verzerrungsstufe siehe
    /// `verzerrung.rs`).
    fn latenz(&self) -> usize {
        0
    }
}
