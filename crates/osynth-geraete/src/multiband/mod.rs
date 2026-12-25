//! Multiband-Dynamik (OSY-61): bis zu sechs frei gesetzte Bänder, jedes mit Kompression oder
//! Expansion (abwärts und aufwärts), in drei Arten der Bandtrennung.
//!
//! Vorbild ist FabFilter Pro-MB; was es kann, kommt aus dem Handbuch und aus Messungen am
//! Messplatz (`docs/geraete-recherche/multiband-pro-mb.md`,
//! `docs/messungen/messplatz/mb-multiband/bericht.md`). Alles ist selbst entworfen; im Code
//! steht, was belegt (B), gemessen (M) und angenommen (A) ist.
//!
//! ## Aufbau
//! * [`kennlinie`]: statische Kennlinie und Reglerwege der Zeiten.
//! * [`filter`]: Abschnitt zweiter Ordnung, Kanten, das dynamische Bandfilter, Hüllkurve.
//! * [`weiche`]: Frequenzweiche des Modus „Minimal“.
//! * [`linear`]: FIR-Bandfilter des Modus „Linear“.
//! * [`kern`]: Bänder ordnen, Detektor, Regelung, Signalweg.
//! * hier: das Gerät ([`Multiband`]) mit Überabtastung, Anzeige ([`MbAnzeige`]) und Latenz
//!   ([`latenz_samples`]).
//!
//! ## Latenz
//! Sample-genau und fest für die Lebensdauer einer Instanz. Sie hängt nur von drei Schaltern
//! ab: Lookahead (an: 20 ms, M), Modus (Linear: zusätzlich `6·P` Samples, bei 48 kHz 3072, M)
//! und Überabtastung (linearphasige Halbbandfilter). Der Lookahead **je Band** ändert sie
//! nicht: Der Signalweg ist immer um die vollen 20 ms verzögert, die Regelung eines Bands
//! entsprechend weniger. So baut die Engine nur neu, wenn einer der drei Schalter kippt, und
//! nicht, während jemand an einem Regler dreht. Eine laufende Instanz übernimmt die drei
//! Schalter nicht (auch nicht aus der Automation); die Engine legt eine neue an.
use crate::bausteine::denormal::Schutz;
use crate::bausteine::ueberabtastung::{Hoch2FirStereo, Runter2FirStereo};
use crate::{Anzeige, AtomF32, Geraet};
use osynth_modell::{MB_BAENDER, MbBand, MbEinstellung, MbModus};
use std::sync::atomic::{AtomicBool, Ordering};

pub mod filter;
pub mod kennlinie;
pub mod kern;
pub mod linear;
pub mod weiche;

pub use kennlinie::Kennlinie;
pub use kern::{BandWerte, Kern, Werte};

/// Was ein Band der Oberfläche zeigt. Der Audio-Thread schreibt, die Oberfläche liest.
pub struct MbBandAnzeige {
    /// Das Band rechnet (angelegt und hat einen Frequenzbereich)
    pub aktiv: AtomicBool,
    /// dynamische Pegeländerung im Augenblick je Kanal (Links/Rechts bzw. Mitte/Seite), dB mit
    /// Vorzeichen: negativ = das Band senkt ab
    pub gain_db: [AtomF32; 2],
    /// stärkste Absenkung seit dem letzten Lesen, dB ≤ 0 (mit `tauschen(0.0)` holen)
    pub gain_min_db: AtomF32,
    /// stärkste Anhebung seit dem letzten Lesen, dB ≥ 0 (mit `tauschen(0.0)` holen)
    pub gain_max_db: AtomF32,
    /// Pegel am Detektor im Augenblick, dBFS (das Signal, auf das das Band hört, nach Kopplung)
    pub detektor_db: AtomF32,
    /// höchster Pegel am Detektor seit dem letzten Lesen, dBFS (mit `tauschen(-200.0)` holen)
    pub detektor_max_db: AtomF32,
}

/// Anzeige der Multiband-Dynamik: je Platz ein Band. Die Abgriffe für den Analyzer (vor, nach,
/// Sidechain) sind die gemeinsamen in [`Anzeige::abgriff`].
pub struct MbAnzeige {
    pub band: [MbBandAnzeige; MB_BAENDER],
}

impl MbAnzeige {
    pub(crate) fn neu() -> MbAnzeige {
        MbAnzeige {
            band: std::array::from_fn(|_| MbBandAnzeige {
                aktiv: AtomicBool::new(false),
                gain_db: [AtomF32::neu(0.0), AtomF32::neu(0.0)],
                gain_min_db: AtomF32::neu(0.0),
                gain_max_db: AtomF32::neu(0.0),
                detektor_db: AtomF32::neu(-200.0),
                detektor_max_db: AtomF32::neu(-200.0),
            }),
        }
    }
}

/// Kennlinie eines Bands aus dem Modell (für die Kurve in der Oberfläche; dieselbe Rechnung
/// wie im Rechenkern).
pub fn kennlinie(b: &MbBand) -> Kennlinie {
    Kennlinie { art: b.art, schwelle: b.schwelle_db, bereich: b.bereich_db, ratio: b.ratio, knie: b.knie_db }
}

/// Einstellungen der Bänder aus dem Modell, wie der Rechenkern sie bekommt (je Platz).
pub fn band_werte(e: &MbEinstellung) -> [BandWerte; MB_BAENDER] {
    let mut w = [BandWerte::default(); MB_BAENDER];
    for b in &e.baender {
        if let Some(z) = w.get_mut(b.platz as usize) {
            *z = BandWerte { benutzt: true, an: b.an, von: b.von_hz, bis: b.bis_hz, flanke_unten: b.flanke_unten, flanke_oben: b.flanke_oben, pegel: b.pegel_db, stumm: b.stumm, ..BandWerte::default() };
        }
    }
    w
}

/// Die Bänder, wie der Rechenkern sie legt (je Platz; `None` = nicht angelegt oder ohne
/// Platz): Überlappungen aufgelöst, mindestens 0,8 Oktaven breit, Grenzen am Rand offen,
/// aneinanderstoßende Bänder teilen sich die Kante (`unten_geteilt`). Für die Oberfläche:
/// Flächen der Bänder, Griffe an den Grenzen, Teilen und Lösen.
pub fn geordnet(e: &MbEinstellung) -> [Option<kern::Geordnet>; MB_BAENDER] {
    kern::ordnen(&band_werte(e), 24_000.0).0
}

/// Pegeländerung des ganzen Geräts in dB bei `f` Hz für die Gains `gain_db` je Platz (Bandpegel
/// plus Regelung, mit Mix). Dieselben Bandgewichte wie im Rechenkern: im Modus „Dynamisch“
/// wirken die Bänder nacheinander, sonst nebeneinander. Für die Kurven der Oberfläche
/// (Pegelkurve, Bereichskurve, Summenkurve im Augenblick).
pub fn kurve_db(e: &MbEinstellung, gain_db: &[f64; MB_BAENDER], f: f64) -> f64 {
    let mut produkt = 1.0;
    let mut summe = 1.0;
    for (i, g) in geordnet(e).iter().enumerate() {
        let Some(g) = g else { continue };
        let form = linear::Bandform { unten: g.bauart.unten.map(|k| (k, g.von)), oben: g.bauart.oben.map(|k| (k, g.bis)) };
        let beitrag = (10f64.powf(gain_db[i] / 20.0) - 1.0) * form.soll(f);
        produkt *= 1.0 + beitrag;
        summe += beitrag;
    }
    20.0 * if e.modus == MbModus::Dynamisch { produkt } else { summe }.max(1.0e-5).log10()
}

// ---------------------------------------------------------------------------
// Überabtastung
// ---------------------------------------------------------------------------

/// Sperrdämpfung der Halbbandfilter in dB
const OS_SPERR_DB: f64 = 100.0;

/// Übergangsbreiten der beiden Stufen (bezogen auf die jeweils hohe Rate): Durchlass bis
/// 20 kHz, höchstens ein Viertel bzw. 0,3.
fn os_uebergang(abtastrate: f64) -> (f64, f64) {
    let a = (2.0 * (0.25 - 20_000.0 / (2.0 * abtastrate))).clamp(0.046, 0.25);
    let b = (2.0 * (0.25 - 20_000.0 / (4.0 * abtastrate))).clamp(0.1, 0.3);
    (a, b)
}

/// Länge eines Halbband-FIR wie `bausteine::ueberabtastung::halbband_fir` sie wählt.
fn fir_laenge(uebergang: f64) -> usize {
    let dw = std::f64::consts::TAU * uebergang.clamp(1.0e-3, 0.49);
    let roh = ((OS_SPERR_DB - 8.0) / (2.285 * dw)).ceil() as usize + 1;
    4 * roh.saturating_sub(3).div_ceil(4) + 3
}

/// Latenz der Überabtastung in Samples des Geräts (Rundweg hinauf und herunter).
pub fn os_latenz(faktor: usize, abtastrate: f64) -> usize {
    let (a, b) = os_uebergang(abtastrate);
    let la = (fir_laenge(a) - 1) / 2;
    match faktor {
        2 => la,
        // zweite Stufe: N − 1 Samples der vierfachen Rate, mit zwei Samples auf ein Vielfaches
        // von vier gebracht
        4 => la + (fir_laenge(b) + 1) / 4,
        _ => 0,
    }
}

/// Auf- und Abwärtstaster für Signal und Sidechain (Stereo-gepaart, linearphasig).
struct Taster {
    faktor: usize,
    hoch_a: [Hoch2FirStereo; 2],
    hoch_b: [Hoch2FirStereo; 2],
    runter_b: Runter2FirStereo,
    runter_a: Runter2FirStereo,
    /// ein Stereo-Sample der doppelten Rate zwischen den Abwärtsstufen (ganzzahlige Latenz bei 4×)
    halb: [f64; 2],
}

impl Taster {
    fn neu(faktor: usize, abtastrate: f64) -> Taster {
        let (a, b) = os_uebergang(abtastrate);
        Taster {
            faktor,
            hoch_a: [Hoch2FirStereo::neu(OS_SPERR_DB, a), Hoch2FirStereo::neu(OS_SPERR_DB, a)],
            hoch_b: [Hoch2FirStereo::neu(OS_SPERR_DB, b), Hoch2FirStereo::neu(OS_SPERR_DB, b)],
            runter_b: Runter2FirStereo::neu(OS_SPERR_DB, b),
            runter_a: Runter2FirStereo::neu(OS_SPERR_DB, a),
            halb: [0.0; 2],
        }
    }

    /// Ein Stereo-Sample des Geräts durch den Kern bei der hohen Rate.
    #[inline]
    fn schritt(&mut self, kern: &mut Kern, x: [f64; 2], sc: Option<[f64; 2]>) -> [f64; 2] {
        let hoch = self.hoch_a[0].schritt(x);
        let sc_hoch = sc.map(|s| self.hoch_a[1].schritt(s));
        if self.faktor == 2 {
            let y0 = kern.schritt(hoch[0], sc_hoch.map(|s| s[0]));
            let y1 = kern.schritt(hoch[1], sc_hoch.map(|s| s[1]));
            return self.runter_a.schritt([y0, y1]);
        }
        let h4_0 = self.hoch_b[0].schritt(hoch[0]);
        let sc4_0 = sc_hoch.map(|s| self.hoch_b[1].schritt(s[0]));
        let y00 = kern.schritt(h4_0[0], sc4_0.map(|s| s[0]));
        let y01 = kern.schritt(h4_0[1], sc4_0.map(|s| s[1]));
        let p0 = self.runter_b.schritt([y00, y01]);

        let h4_1 = self.hoch_b[0].schritt(hoch[1]);
        let sc4_1 = sc_hoch.map(|s| self.hoch_b[1].schritt(s[1]));
        let y10 = kern.schritt(h4_1[0], sc4_1.map(|s| s[0]));
        let y11 = kern.schritt(h4_1[1], sc4_1.map(|s| s[1]));
        let p1 = self.runter_b.schritt([y10, y11]);

        let aus = self.runter_a.schritt([self.halb, p0]);
        self.halb = p1;
        aus
    }

    /// Blockweise Verarbeitung (`ein.len() <= 32 / faktor`): ein AVX2+FMA-Eintritt je FIR-Stufe
    /// und register-gepinnter `Kern::prozess_stueck` (bitgleich zu `Taster::schritt`).
    #[inline]
    fn prozess_stueck(&mut self, kern: &mut Kern, ein: &[[f64; 2]], sc: Option<&[[f64; 2]]>, aus: &mut [[f64; 2]]) {
        let m = ein.len();
        debug_assert!(m * self.faktor <= 32 && aus.len() >= m);
        let mut buf2 = [[0.0f64; 2]; 17];
        let mut sc2 = [[0.0f64; 2]; 16];
        if self.faktor == 2 {
            let mut buf = [[0.0f64; 2]; 32];
            let mut sc_buf = [[0.0f64; 2]; 32];
            self.hoch_a[0].schritt_stueck(ein, &mut buf[..2 * m]);
            let sc_slice = sc.map(|s| {
                self.hoch_a[1].schritt_stueck(s, &mut sc_buf[..2 * m]);
                &sc_buf[..2 * m]
            });
            kern.prozess_stueck(&mut buf[..2 * m], sc_slice);
            self.runter_a.schritt_stueck(&buf[..2 * m], &mut aus[..m]);
            return;
        }
        let mut buf4 = [[0.0f64; 2]; 32];
        let mut sc4 = [[0.0f64; 2]; 32];
        self.hoch_a[0].schritt_stueck(ein, &mut buf2[..2 * m]);
        self.hoch_b[0].schritt_stueck(&buf2[..2 * m], &mut buf4[..4 * m]);
        let sc_slice = sc.map(|s| {
            self.hoch_a[1].schritt_stueck(s, &mut sc2[..2 * m]);
            self.hoch_b[1].schritt_stueck(&sc2[..2 * m], &mut sc4[..4 * m]);
            &sc4[..4 * m]
        });
        kern.prozess_stueck(&mut buf4[..4 * m], sc_slice);
        self.runter_b.schritt_stueck(&buf4[..4 * m], &mut buf2[1..2 * m + 1]);
        buf2[0] = self.halb;
        self.halb = buf2[2 * m];
        self.runter_a.schritt_stueck(&buf2[..2 * m], &mut aus[..m]);
    }

    fn zuruecksetzen(&mut self) {
        for h in self.hoch_a.iter_mut().chain(&mut self.hoch_b) {
            h.zuruecksetzen();
        }
        self.runter_a.zuruecksetzen();
        self.runter_b.zuruecksetzen();
        self.halb = [0.0; 2];
    }
}

// ---------------------------------------------------------------------------
// Latenz
// ---------------------------------------------------------------------------

/// Latenz in Samples aus den drei Schaltern, die sie bestimmen.
pub fn latenz_aus(modus: MbModus, ueberabtastung: usize, lookahead_an: bool, abtastrate: f64) -> usize {
    let sr = abtastrate.max(8000.0);
    let lookahead = if lookahead_an { kern::lookahead_samples(sr) } else { 0 };
    let weiche = if modus == MbModus::Linear { linear::latenz(sr) } else { 0 };
    lookahead + weiche + os_latenz(ueberabtastung, sr)
}

/// Latenz in Samples, die das Gerät mit diesen Einstellungen bei dieser Abtastrate meldet.
pub fn latenz_samples(e: &MbEinstellung, abtastrate: f64) -> usize {
    latenz_aus(e.modus, e.ueberabtastung.faktor(), e.lookahead_an, abtastrate)
}

// ---------------------------------------------------------------------------
// Gerät
// ---------------------------------------------------------------------------

/// Die Multiband-Dynamik als [`Geraet`].
pub struct Multiband {
    sr: f64,
    werte: Werte,
    /// entsteht beim ersten [`Geraet::einrasten`] (dann stehen Modus, Überabtastung und
    /// Lookahead fest)
    kern: Option<Box<Kern>>,
    taster: Option<Box<Taster>>,
    latenz: usize,
    /// Stille-Schnellpfad (blockgrößen-invariant): `false`, solange alle Zustände sauber auf 0 ruhen
    hat_signal: bool,
    stille_proben: usize,
    stille_schwelle: usize,
}

impl Multiband {
    pub fn neu(abtastrate: f64, _max_block: usize) -> Multiband {
        Multiband {
            sr: abtastrate.max(8000.0),
            werte: Werte::default(),
            kern: None,
            taster: None,
            latenz: 0,
            hat_signal: false,
            stille_proben: 0,
            stille_schwelle: 0,
        }
    }

    /// Zahl der Samples, deren Ausgang keine Zahl war und verworfen wurde (Selbstheilung).
    pub fn geheilt(&self) -> u64 {
        self.kern.as_ref().map_or(0, |k| k.geheilt)
    }

    fn anzeige_schreiben(kern: &mut Kern, anzeige: &Anzeige) {
        let (mut tiefste, mut pegel) = (0.0f64, -200.0f64);
        for (platz, a) in anzeige.multiband.band.iter().enumerate() {
            match kern.band_stand(platz) {
                Some(s) => {
                    a.aktiv.store(true, Ordering::Relaxed);
                    a.gain_db[0].setzen(s.dyn_db[0] as f32);
                    a.gain_db[1].setzen(s.dyn_db[1] as f32);
                    if (s.dyn_min as f32) < a.gain_min_db.lesen() {
                        a.gain_min_db.setzen(s.dyn_min as f32);
                    }
                    a.gain_max_db.anheben(s.dyn_max as f32);
                    a.detektor_db.setzen(s.pegel_db as f32);
                    a.detektor_max_db.anheben(s.pegel_max as f32);
                    tiefste = tiefste.min(s.dyn_min);
                    pegel = pegel.max(s.pegel_db);
                }
                None => a.aktiv.store(false, Ordering::Relaxed),
            }
        }
        anzeige.minderung_db.setzen(-tiefste as f32);
        anzeige.minderung_max_db.anheben(-tiefste as f32);
        anzeige.detektor_db.setzen(pegel as f32);
    }
}

impl Geraet for Multiband {
    fn parameter(&mut self, id: u32, wert: f64) {
        self.werte.setzen(id, wert);
        if let Some(k) = self.kern.as_mut() {
            k.parameter(id, wert);
        }
    }

    /// Das erste Einrasten legt den Rechenkern an (reserviert, darum außerhalb des
    /// Audio-Threads, wie `Instanz::neu` es tut) und damit die Latenz fest.
    fn einrasten(&mut self) {
        match self.kern.as_mut() {
            Some(k) => {
                k.werte_setzen(&self.werte);
                k.einrasten();
            }
            None => {
                let os = self.werte.ueberabtastung;
                let k = Kern::neu(self.sr * os as f64, &self.werte, os);
                self.stille_schwelle = k.stille_abkling_intern().div_ceil(os) + os_latenz(os, self.sr) + 64;
                self.kern = Some(Box::new(k));
                self.taster = (os > 1).then(|| Box::new(Taster::neu(os, self.sr)));
                self.latenz = latenz_aus(self.werte.modus, os, self.werte.lookahead_an, self.sr);
            }
        }
        if let Some(t) = self.taster.as_mut() {
            t.zuruecksetzen();
        }
        self.hat_signal = false;
        self.stille_proben = 0;
    }

    fn latenz(&self) -> usize {
        self.latenz
    }

    fn prozess(&mut self, l: &mut [f32], r: &mut [f32], sidechain: Option<[&[f32]; 2]>, anzeige: &Anzeige) {
        let _schutz = Schutz::an();
        let Some(kern) = self.kern.as_mut() else { return };
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        let sidechain = sidechain.filter(|[a, b]| a.len() >= n && b.len() >= n);
        let os = self.taster.as_ref().map_or(1, |t| t.faktor);
        let mut start = 0usize;

        // O(1)-Stille-Schnellpfad: bitgleich blockgrößen-invariant (bis zum ersten Nicht-Null-Sample)
        if !self.hat_signal && kern.ruht_fuer_stille() {
            let mut still_bis = n;
            for i in 0..n {
                let sc_still = match sidechain {
                    Some([a, b]) => a[i] == 0.0 && b[i] == 0.0,
                    None => true,
                };
                if l[i] != 0.0 || r[i] != 0.0 || !sc_still {
                    still_bis = i;
                    break;
                }
            }
            if still_bis > 0 {
                kern.vorruecken_stille(still_bis * os);
                l[..still_bis].fill(0.0);
                r[..still_bis].fill(0.0);
                if still_bis == n {
                    Self::anzeige_schreiben(kern, anzeige);
                    return;
                }
                start = still_bis;
            }
            self.hat_signal = true;
            self.stille_proben = 0;
        }

        let heil = |v: f32| if v.is_finite() { v as f64 } else { 0.0 };
        let schwelle = self.stille_schwelle;
        let max_stueck = (32 / os).max(1);
        let mut ein_buf = [[0.0f64; 2]; 32];
        let mut sc_buf = [[0.0f64; 2]; 32];
        let mut aus_buf = [[0.0f64; 2]; 32];
        let mut i = start;
        while i < n {
            // Wenn der Stille-Abklingzähler kurz vor dem Einrasten steht, sampleweise weiterlaufen,
            // damit der Übergang exakt sample- und blockgrößen-invariant bleibt.
            if self.stille_proben + max_stueck < schwelle && i + 1 < n {
                let m = (n - i).min(max_stueck);
                for k in 0..m {
                    ein_buf[k] = [heil(l[i + k]), heil(r[i + k])];
                }
                let sc_slice = sidechain.map(|[a, b]| {
                    for k in 0..m {
                        sc_buf[k] = [heil(a[i + k]), heil(b[i + k])];
                    }
                    &sc_buf[..m]
                });
                match self.taster.as_mut() {
                    Some(t) => t.prozess_stueck(kern, &ein_buf[..m], sc_slice, &mut aus_buf[..m]),
                    None => {
                        kern.prozess_stueck(&mut ein_buf[..m], sc_slice);
                        aus_buf[..m].copy_from_slice(&ein_buf[..m]);
                    }
                }
                for k in 0..m {
                    let xl_raw = l[i + k];
                    let xr_raw = r[i + k];
                    let sc_zero = match sidechain {
                        Some([a, b]) => a[i + k] == 0.0 && b[i + k] == 0.0,
                        None => true,
                    };
                    let y = aus_buf[k];
                    let yl = if y[0].is_finite() { y[0] as f32 } else { 0.0 };
                    let yr = if y[1].is_finite() { y[1] as f32 } else { 0.0 };
                    l[i + k] = yl;
                    r[i + k] = yr;
                    if xl_raw == 0.0 && xr_raw == 0.0 && sc_zero && yl == 0.0 && yr == 0.0 {
                        self.stille_proben += 1;
                    } else {
                        self.stille_proben = 0;
                    }
                }
                i += m;
                continue;
            }
            let xl_raw = l[i];
            let xr_raw = r[i];
            let x = [heil(xl_raw), heil(xr_raw)];
            let (sc, sc_zero) = match sidechain {
                Some([a, b]) => {
                    let al = a[i];
                    let br = b[i];
                    (Some([heil(al), heil(br)]), al == 0.0 && br == 0.0)
                }
                None => (None, true),
            };
            let y = match self.taster.as_mut() {
                Some(t) => t.schritt(kern, x, sc),
                None => kern.schritt(x, sc),
            };
            let yl = if y[0].is_finite() { y[0] as f32 } else { 0.0 };
            let yr = if y[1].is_finite() { y[1] as f32 } else { 0.0 };
            l[i] = yl;
            r[i] = yr;
            if xl_raw == 0.0 && xr_raw == 0.0 && sc_zero && yl == 0.0 && yr == 0.0 {
                self.stille_proben += 1;
                if self.stille_proben >= schwelle && kern.zustand_still() {
                    kern.leise_zuruecksetzen();
                    if let Some(t) = self.taster.as_mut() {
                        t.zuruecksetzen();
                    }
                    self.hat_signal = false;
                    self.stille_proben = 0;
                    // Rest des Blocks prüfen (blockgrößen-invariant)
                    i += 1;
                    if i < n {
                        let mut still_bis = n;
                        for j in i..n {
                            let sc_s = match sidechain {
                                Some([a, b]) => a[j] == 0.0 && b[j] == 0.0,
                                None => true,
                            };
                            if l[j] != 0.0 || r[j] != 0.0 || !sc_s {
                                still_bis = j;
                                break;
                            }
                        }
                        if still_bis > i {
                            kern.vorruecken_stille((still_bis - i) * os);
                            l[i..still_bis].fill(0.0);
                            r[i..still_bis].fill(0.0);
                            i = still_bis;
                        }
                        if i < n {
                            self.hat_signal = true;
                        }
                    }
                    continue;
                }
            } else {
                self.stille_proben = 0;
            }
            i += 1;
        }
        Self::anzeige_schreiben(kern, anzeige);
    }

    fn zuruecksetzen(&mut self) {
        if let Some(k) = self.kern.as_mut() {
            k.zuruecksetzen();
        }
        if let Some(t) = self.taster.as_mut() {
            t.zuruecksetzen();
        }
        self.hat_signal = false;
        self.stille_proben = 0;
    }
}
