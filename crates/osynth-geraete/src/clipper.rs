//! Clipper (OSY-108): schneidet ab, was über die Decke geht, von hart bis weich.
//!
//! Vorbild für den Umfang ist StandardCLIP: Eingang, Decke, Form der Kennlinie, Ausgang,
//! Überabtastung und eine Anzeige dessen, was abgeschnitten wird. Gemessen am Original ist
//! nichts (keine Freigabe, Auftrag 0293); alles hier ist ein eigener Entwurf aus Bausteinen des
//! Limiters (OSY-60).
//!
//! ## Signalfluss
//!
//! ```text
//! Eingang ─ × Eingang ─ ÷ Decke ─┬─ ohne Überabtastung: Kennlinie ────────────────────────────┬─ × Decke ─ × Ausgang ─ Ausgang
//!                                └─ [hoch N×] ─ Kennlinie (ADAA) ─ Ausgleich ─ [runter] ─ Wachstufe ─┘
//! ```
//!
//! * **Kennlinie** ([`KnieClip`], B): bis `1 − w` unverändert, dann eine Parabel mit stetiger
//!   Steigung, die bei `1 + w` waagrecht die Decke erreicht. `w` ist die Weichheit; 0 ist hartes
//!   Abschneiden. Unterhalb des Knies ist das Gerät linear: Leises bleibt unberührt.
//! * **Überabtastung** (B): die linearphasige Halbband-Kaskade des Limiters ([`KaskadeHoch`],
//!   [`KaskadeRunter`], 110 dB Sperrdämpfung je Stufe). Bei der hohen Rate rechnet die Kennlinie
//!   mit **ADAA** erster Ordnung (Parker, Zavalishin, Le Bivic 2016): Statt einzelner Punkte
//!   wird über die Strecke zwischen zwei Samples gemittelt, das senkt das Aliasing um
//!   Größenordnungen. Ihr Höhenabfall und ihre halbe Sample Laufzeit hebt ein einpoliger
//!   Ausgleich wieder auf (zusammen flach im Nutzband; siehe Test `linear_unter_dem_knie`).
//! * **Wachstufe** (B, M): Das Filter beim Heruntertasten schwingt an abgeschnittenen Kanten
//!   über (bis rund 1 dB). Damit trotzdem kein Sample des Ausgangs über der Decke liegt, setzt
//!   die Wachstufe des Limiters ([`Wache`]) die Decke am fertigen Signal durch: Sie senkt um
//!   einen Überschwinger herum weich ab, statt ihn abzuschneiden, und lässt die Absenkung sehr
//!   langsam ausklingen ([`WACHE_RELEASE_S`]). Solange abgeschnitten wird, liegt der Ausgang
//!   deshalb tiefer, als die Kennlinie allein ergäbe (M: an einem Ton 0,14 dB, an dichtem
//!   Programm mit 12 dB in der Decke 1,4 LU); seine Spitzen liegen auf der Decke. Zwei einfachere Wege
//!   sind gemessen schlechter: Ein hartes Abschneiden an dieser Stelle wäre ein zweiter
//!   Clipper ohne Überabtastung (Aliasing −28 dB), und eine Absenkung, die jedem einzelnen
//!   Überschwinger folgt (10 ms Release wie im Limiter), erzeugt Nebenlinien bei −60 dB: Wie
//!   hoch ein Überschwinger an den Samples liegt, hängt davon ab, wie sie gerade zur
//!   Schwingung stehen. Nebenbei misst die Wachstufe die wahre Spitze.
//! * **Ohne Überabtastung** rechnet die Kennlinie Punkt für Punkt: keine Latenz, unter dem Knie
//!   bitgenau der Eingang, dafür Aliasing, sobald abgeschnitten wird.
//!
//! ## Latenz
//! Ohne Überabtastung 0. Mit Überabtastung die Laufzeit der Kaskade, auf ganze Samples
//! aufgefüllt, und die der Wachstufe ([`latenz_samples`]; bei 48 kHz und 4× sind das 3,2 ms),
//! fest für die Lebensdauer einer Instanz: Wechselt die
//! Überabtastung, legt die Engine eine neue Instanz an. ADAA und Ausgleich lassen zusammen
//! 0,056 Samples der hohen Rate übrig (bei 4× also 0,014 Samples der Basisrate) (B, gerechnet).
//!
//! ## Anzeige
//! [`ClipAnzeige`]: Verlauf von Eingangsspitze, Ausgangsspitze und abgeschnittenem Pegel (rund
//! 60 Punkte je Sekunde), dazu die wahre Spitze am Ausgang nach BS.1770-4 Anhang 2
//! ([`Zwischenspitze`], der Detektor des Limiters). Ohne Überabtastung rechnet die wahre Spitze
//! nur, solange das Fenster des Geräts offen ist; mit Überabtastung liefert sie die Wachstufe.
use crate::bausteine::denormal::Schutz;
use crate::bausteine::glaettung::{Rampe, db_zu_faktor};
use crate::bausteine::saettigung::{AdaaAusgleich, Kennlinie, KnieClip};
use crate::bausteine::ueberabtastung::{KASKADE_FAKTOR, KASKADE_STUFEN, KaskadeHochStereo, KaskadeRunterStereo, kaskade_auffuellen, kaskade_latenz};
use crate::limiter::spitzen::Zwischenspitze;
use crate::limiter::wache::{Wachart, Wache};
use crate::{Anzeige, AtomF32, Geraet, LimiterVerlauf};
use osynth_modell::{ClipEinstellung, ClipUeberabtastung, clip_param};
use std::sync::atomic::Ordering;

/// Dauer, in der Eingang, Decke, Weichheit und Ausgang gleiten
const RAMPE_S: f64 = 0.010;
/// So langsam klingt die Absenkung der Wachstufe aus (A, am Messplatz gewählt): Zwischen zwei
/// Überschwingern ändert sie sich dann praktisch nicht. Gemessen an einem Ton von 1 kHz, 12 dB
/// in die Decke, 4×: Nebenlinien neben dem Grundton bei −60 dB mit 10 ms und mit 0,4 s, −76 dB
/// mit 3 s, −82 dB mit 6 s.
pub const WACHE_RELEASE_S: f64 = 6.0;
/// Punkte des Verlaufs je Sekunde
const VERLAUF_JE_S: f64 = 60.0;
/// Unter diesem Abstand zweier Samples rechnet die ADAA-Stufe mit dem Ersatzzweig.
const ADAA_GRENZE: f64 = 1.0e-6;

/// Was der Clipper der Oberfläche zeigt. Der Audio-Thread schreibt, die Oberfläche liest.
pub struct ClipAnzeige {
    /// je Punkt: Spitze am Eingang nach „Eingang“ (linear), was die Kennlinie aus dieser Spitze
    /// macht (linear, vor „Ausgang“), abgeschnittener Pegel in dB (≥ 0). Der mittlere Wert ist
    /// gerechnet, nicht am Ausgang gemessen: Mit Überabtastung liegt der Ausgang um die
    /// Absenkung der Wachstufe tiefer, und das ist nicht „abgeschnitten“.
    pub verlauf: LimiterVerlauf,
    /// Decke im Augenblick, linear (für die Linie im Verlauf)
    pub decke: AtomF32,
    /// größter abgeschnittener Pegel seit dem letzten Lesen, dB ≥ 0 (mit `tauschen(0.0)` holen)
    pub abgeschnitten_max_db: AtomF32,
    /// wahre Spitze am Ausgang seit dem letzten Lesen, dBTP (mit `tauschen(-200.0)` holen)
    pub tp_db: AtomF32,
}

impl ClipAnzeige {
    pub(crate) fn neu() -> ClipAnzeige {
        ClipAnzeige { verlauf: LimiterVerlauf::neu(), decke: AtomF32::neu(1.0), abgeschnitten_max_db: AtomF32::neu(0.0), tp_db: AtomF32::neu(-200.0) }
    }
}

/// Stufen der Kaskade zu einer Einstellung (0 = keine Überabtastung).
fn stufen_von(u: ClipUeberabtastung) -> usize {
    (u as usize).min(KASKADE_STUFEN)
}

/// Gemeldete Latenz des Clippers in Samples: 0 ohne Überabtastung, sonst die aufgefüllte
/// Laufzeit der Kaskade und die der Wachstufe.
pub fn latenz_samples(e: &ClipEinstellung, abtastrate: f64) -> usize {
    latenz_stufen(stufen_von(e.ueberabtastung), abtastrate.max(1000.0))
}

fn latenz_stufen(stufen: usize, fs: f64) -> usize {
    if stufen == 0 { 0 } else { kaskade_latenz(stufen, fs) + Wache::LATENZ }
}

/// ADAA erster Ordnung für [`KnieClip`], dessen Knie sich ändern darf: Wechselt das Knie, wird
/// die Stammfunktion des letzten Samples mit dem neuen Knie nachgerechnet. Sonst stünden im
/// Differenzenquotienten zwei verschiedene Kennlinien, und eine Fahrt der Weichheit knackte.
#[derive(Clone, Copy, Debug, Default)]
struct Adaa {
    x1: f64,
    f1: f64,
    knie: f64,
}

impl Adaa {
    #[inline]
    fn schritt(&mut self, k: &KnieClip, x: f64) -> f64 {
        if k.knie != self.knie {
            self.knie = k.knie;
            self.f1 = k.f0(self.x1);
        }
        let f0 = k.f0(x);
        let d = x - self.x1;
        let y = if d.abs() < ADAA_GRENZE { k.f(0.5 * (x + self.x1)) } else { (f0 - self.f1) / d };
        self.x1 = x;
        self.f1 = f0;
        y
    }
}

/// Verzögerung um bis zu 31 Samples der hohen Rate (füllt die Laufzeit der Kaskade auf ganze
/// Samples der Basisrate auf).
#[derive(Clone, Copy, Debug)]
struct Auffuellen {
    puffer: [f64; KASKADE_FAKTOR],
    pos: usize,
    n: usize,
}

impl Auffuellen {
    fn neu(n: usize) -> Auffuellen {
        Auffuellen { puffer: [0.0; KASKADE_FAKTOR], pos: 0, n: n.min(KASKADE_FAKTOR) }
    }

    #[inline]
    fn schritt(&mut self, x: f64) -> f64 {
        if self.n == 0 {
            return x;
        }
        let y = self.puffer[self.pos];
        self.puffer[self.pos] = x;
        self.pos += 1;
        if self.pos == self.n {
            self.pos = 0;
        }
        y
    }
}

pub struct Clipper {
    sr: f64,
    /// Stufen der Kaskade dieser Instanz (0 = keine Überabtastung)
    stufen: usize,
    /// nach dem ersten Einrasten steht die Latenz fest
    fest: bool,
    latenz: usize,
    eingang_db: f64,
    ausgang_db: f64,
    angleichen: bool,
    eingang: Rampe,
    decke: Rampe,
    weichheit: Rampe,
    ausgang: Rampe,
    hoch: KaskadeHochStereo,
    runter: KaskadeRunterStereo,
    adaa: [Adaa; 2],
    ausgleich: [AdaaAusgleich; 2],
    auffuellen: [Auffuellen; 2],
    /// setzt mit Überabtastung die Decke am fertigen Signal durch
    wache: [Wache; 2],
    /// wahre Spitze ohne Überabtastung (mit ihr misst die Wachstufe)
    tp: [Zwischenspitze; 2],
    /// Betrag des Eingangs (nach „Eingang“, beide Kanäle), um die Latenz verzögert: So stehen
    /// im Verlauf Eingang und Ausgang desselben Augenblicks übereinander
    ein_ring: Box<[f64]>,
    ein_pos: usize,
    // Sammler für einen Punkt des Verlaufs
    spalte: usize,
    spalte_i: usize,
    ein_max: f64,
    /// größter Eingangspegel der Spalte bezogen auf die Decke
    norm_max: f64,
    norm_weich: f64,
    // O(1)-Stille-Schnellpfad (blockgrößen-invariant)
    hat_signal: bool,
    stille_proben: usize,
}

impl Clipper {
    pub fn neu(abtastrate: f64, _max_block: usize) -> Clipper {
        let sr = abtastrate.max(1000.0);
        let d = ClipEinstellung::default();
        let stufen = stufen_von(d.ueberabtastung);
        Clipper {
            sr,
            stufen,
            fest: false,
            latenz: latenz_stufen(stufen, sr),
            eingang_db: d.eingang_db,
            ausgang_db: d.ausgang_db,
            angleichen: d.angleichen,
            eingang: Rampe::neu(db_zu_faktor(d.eingang_db), RAMPE_S, sr),
            decke: Rampe::neu(db_zu_faktor(d.decke_db), RAMPE_S, sr),
            weichheit: Rampe::neu(d.weichheit, RAMPE_S, sr),
            ausgang: Rampe::neu(db_zu_faktor(d.ausgang_db), RAMPE_S, sr),
            hoch: KaskadeHochStereo::neu(sr),
            runter: KaskadeRunterStereo::neu(sr),
            adaa: [Adaa::default(); 2],
            ausgleich: [AdaaAusgleich::default(); 2],
            auffuellen: [Auffuellen::neu(kaskade_auffuellen(stufen, sr)); 2],
            // die ganze Absenkung klingt langsam aus: Sie steht über die Schwingung eines Tons still
            wache: [Wache::mit_sockel(sr, 1.0, WACHE_RELEASE_S), Wache::mit_sockel(sr, 1.0, WACHE_RELEASE_S)],
            tp: [Zwischenspitze::neu(); 2],
            // für die längste Latenz reserviert: Ein Wechsel der Stufe reserviert nichts
            ein_ring: vec![0.0; latenz_stufen(KASKADE_STUFEN, sr) + 1].into_boxed_slice(),
            ein_pos: 0,
            spalte: (sr / VERLAUF_JE_S).round().max(1.0) as usize,
            spalte_i: 0,
            ein_max: 0.0,
            norm_max: 0.0,
            norm_weich: 0.0,
            hat_signal: false,
            stille_proben: 0,
        }
    }

    fn ausgang_ziel(&self) -> f64 {
        db_zu_faktor(self.ausgang_db - if self.angleichen { self.eingang_db } else { 0.0 })
    }

    fn stufen_setzen(&mut self, stufen: usize) {
        self.stufen = stufen;
        self.latenz = latenz_stufen(stufen, self.sr);
        self.auffuellen = [Auffuellen::neu(kaskade_auffuellen(stufen, self.sr)); 2];
        self.filter_leeren();
    }

    fn filter_leeren(&mut self) {
        self.hoch.zuruecksetzen();
        self.runter.zuruecksetzen();
        for k in 0..2 {
            self.adaa[k] = Adaa::default();
            self.ausgleich[k].zuruecksetzen();
            self.auffuellen[k] = Auffuellen::neu(self.auffuellen[k].n);
            self.wache[k].zuruecksetzen();
        }
        self.ein_ring.fill(0.0);
        self.ein_pos = 0;
    }

    #[inline]
    fn rampen_ruhen(&self) -> bool {
        !self.eingang.laeuft() && !self.decke.laeuft() && !self.weichheit.laeuft() && !self.ausgang.laeuft()
    }

    #[inline]
    fn zustand_still(&self) -> bool {
        self.adaa[0].x1 == 0.0
            && self.adaa[1].x1 == 0.0
            && self.ausgleich[0].still()
            && self.ausgleich[1].still()
            && self.wache[0].still()
            && self.wache[1].still()
    }

    #[inline]
    fn stille_vorruecken(&mut self, m: usize, az: &ClipAnzeige) {
        if m == 0 {
            return;
        }
        let decke = self.decke.wert();
        let mut rest = m;
        while self.spalte_i + rest >= self.spalte {
            rest -= self.spalte - self.spalte_i;
            self.spalte_i = 0;
            let soll = KnieClip { knie: self.norm_weich }.f(self.norm_max);
            let ab_db = if self.norm_max > soll && soll > 0.0 { 20.0 * (self.norm_max / soll).log10() } else { 0.0 };
            az.verlauf.schieben(self.ein_max as f32, (soll * decke) as f32, ab_db as f32);
            az.abgeschnitten_max_db.anheben(ab_db as f32);
            az.decke.setzen(decke as f32);
            self.ein_max = 0.0;
            self.norm_max = 0.0;
        }
        self.spalte_i += rest;
    }

    /// Stereo-Sample, bezogen auf die Decke (Decke = ±1). Liefert `([yL, yR], [tpL, tpR])`.
    #[inline]
    fn stereo(&mut self, x: [f64; 2], clip: &KnieClip) -> ([f64; 2], [f64; 2]) {
        if self.stufen == 0 {
            return ([clip.f(x[0]), clip.f(x[1])], [0.0, 0.0]);
        }
        let n = 1usize << self.stufen;
        let mut buf = [[0.0f64; 2]; KASKADE_FAKTOR];
        self.hoch.schritt(x, self.stufen, &mut buf);
        for v in buf[..n].iter_mut() {
            let y0 = self.ausgleich[0].schritt(self.adaa[0].schritt(clip, v[0]));
            let y1 = self.ausgleich[1].schritt(self.adaa[1].schritt(clip, v[1]));
            *v = [self.auffuellen[0].schritt(y0), self.auffuellen[1].schritt(y1)];
        }
        let unten = self.runter.schritt(&buf, self.stufen);
        let (y0, tp0) = self.wache[0].schritt(unten[0], Wachart::Sample, 1.0);
        let (y1, tp1) = self.wache[1].schritt(unten[1], Wachart::Sample, 1.0);
        ([y0.clamp(-1.0, 1.0), y1.clamp(-1.0, 1.0)], [tp0, tp1])
    }
}

impl Geraet for Clipper {
    fn parameter(&mut self, id: u32, wert: f64) {
        use clip_param::*;
        if !wert.is_finite() {
            return;
        }
        match id {
            EINGANG => {
                self.eingang_db = wert.clamp(-24.0, 24.0);
                self.eingang.ziel(db_zu_faktor(self.eingang_db));
                self.ausgang.ziel(self.ausgang_ziel());
            }
            DECKE => self.decke.ziel(db_zu_faktor(wert.clamp(-24.0, 0.0))),
            WEICHHEIT => self.weichheit.ziel(wert.clamp(0.0, 1.0)),
            AUSGANG => {
                self.ausgang_db = wert.clamp(-24.0, 24.0);
                self.ausgang.ziel(self.ausgang_ziel());
            }
            ANGLEICHEN => {
                self.angleichen = wert >= 0.5;
                self.ausgang.ziel(self.ausgang_ziel());
            }
            UEBERABTASTUNG => {
                let stufen = stufen_von(ClipUeberabtastung::aus_index(wert.round().max(0.0) as usize));
                // Eine laufende Instanz behält ihre Latenz. Ändert die neue Stufe sie, legt die
                // Engine eine neue Instanz an; ändert sie sie nicht, wird hier umgeschaltet.
                if stufen != self.stufen && (!self.fest || latenz_stufen(stufen, self.sr) == self.latenz) {
                    self.stufen_setzen(stufen);
                }
            }
            _ => {}
        }
    }

    fn einrasten(&mut self) {
        self.eingang.einrasten();
        self.decke.einrasten();
        self.weichheit.einrasten();
        self.ausgang.einrasten();
        self.fest = true;
    }

    fn latenz(&self) -> usize {
        self.latenz
    }

    fn prozess(&mut self, l: &mut [f32], r: &mut [f32], _sidechain: Option<[&[f32]; 2]>, anzeige: &Anzeige) {
        let _schutz = Schutz::an();
        let az = &anzeige.clipper;
        let messen = anzeige.analyzer_an.load(Ordering::Relaxed);
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }
        // O(1)-Stille-Schnellpfad (blockgrößen-invariant)
        let mut start = 0usize;
        if !self.hat_signal && self.rampen_ruhen() {
            let mut still_bis = n;
            for i in 0..n {
                if l[i] != 0.0 || r[i] != 0.0 {
                    still_bis = i;
                    break;
                }
            }
            if still_bis > 0 {
                self.stille_vorruecken(still_bis, az);
                l[..still_bis].fill(0.0);
                r[..still_bis].fill(0.0);
                if still_bis == n {
                    return;
                }
                start = still_bis;
            }
            self.hat_signal = true;
            self.stille_proben = 0;
        }

        let schwelle = self.latenz + 64;
        let mut tp_max = 0.0f64;
        let mut i = start;
        while i < n {
            // Selbstheilung gegen einseitiges wie beidseitiges NaN/Inf
            let l_raw = l[i];
            let r_raw = r[i];
            let ein = [if l_raw.is_finite() { l_raw as f64 } else { 0.0 }, if r_raw.is_finite() { r_raw as f64 } else { 0.0 }];
            let g_ein = self.eingang.weiter();
            let decke = self.decke.weiter();
            let inv_decke = 1.0 / decke;
            let g_aus = self.ausgang.weiter();
            let clip = KnieClip { knie: self.weichheit.weiter() };
            // Eingang für die Anzeige, zeitgleich zum Ausgang
            let jetzt = (ein[0].abs().max(ein[1].abs())) * g_ein;
            let betrag = if self.latenz == 0 {
                jetzt
            } else {
                let alt = self.ein_ring[self.ein_pos];
                self.ein_ring[self.ein_pos] = jetzt;
                self.ein_pos = if self.ein_pos + 1 >= self.latenz { 0 } else { self.ein_pos + 1 };
                alt
            };
            self.ein_max = self.ein_max.max(betrag);
            let norm = betrag * inv_decke;
            if norm > self.norm_max {
                self.norm_max = norm;
                self.norm_weich = clip.knie;
            }
            let (y_raw, tp_raw) = self.stereo([ein[0] * g_ein * inv_decke, ein[1] * g_ein * inv_decke], &clip);
            let mut aus = [0.0f64; 2];
            for k in 0..2 {
                let (mut y, mut tp) = (y_raw[k] * decke, tp_raw[k] * decke * g_aus);
                if !y.is_finite() || !tp.is_finite() {
                    self.filter_leeren();
                    y = 0.0;
                    tp = 0.0;
                }
                aus[k] = y * g_aus;
                tp_max = tp_max.max(if self.stufen > 0 {
                    tp
                } else if messen {
                    self.tp[k].schritt(aus[k])
                } else {
                    0.0
                });
            }
            let out_l = aus[0] as f32;
            let out_r = aus[1] as f32;
            l[i] = out_l;
            r[i] = out_r;
            // Verlauf: ein Punkt je Spalte, unabhängig von der Blockgröße
            self.spalte_i += 1;
            if self.spalte_i >= self.spalte {
                self.spalte_i = 0;
                let soll = KnieClip { knie: self.norm_weich }.f(self.norm_max);
                let ab_db = if self.norm_max > soll && soll > 0.0 { 20.0 * (self.norm_max / soll).log10() } else { 0.0 };
                az.verlauf.schieben(self.ein_max as f32, (soll * decke) as f32, ab_db as f32);
                az.abgeschnitten_max_db.anheben(ab_db as f32);
                az.decke.setzen(decke as f32);
                self.ein_max = 0.0;
                self.norm_max = 0.0;
            }
            if l_raw == 0.0 && r_raw == 0.0 && out_l == 0.0 && out_r == 0.0 {
                self.stille_proben += 1;
                if self.stille_proben >= schwelle && self.rampen_ruhen() && self.zustand_still() {
                    self.filter_leeren();
                    for t in self.tp.iter_mut() {
                        t.zuruecksetzen();
                    }
                    self.hat_signal = false;
                    self.stille_proben = 0;
                    i += 1;
                    if i < n {
                        let mut still_bis = n;
                        for j in i..n {
                            if l[j] != 0.0 || r[j] != 0.0 {
                                still_bis = j;
                                break;
                            }
                        }
                        if still_bis > i {
                            self.stille_vorruecken(still_bis - i, az);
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
        if tp_max > 0.0 {
            az.tp_db.anheben((20.0 * tp_max.max(1.0e-10).log10()) as f32);
        }
    }

    fn zuruecksetzen(&mut self) {
        self.filter_leeren();
        for t in self.tp.iter_mut() {
            t.zuruecksetzen();
        }
        self.spalte_i = 0;
        self.ein_max = 0.0;
        self.norm_max = 0.0;
        self.hat_signal = false;
        self.stille_proben = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bausteine::saettigung::Adaa1;

    #[test]
    fn adaa_mit_wanderndem_knie_gleicht_dem_baustein_bei_festem_knie() {
        // festes Knie: bitgleich zu `Adaa1`
        let k = KnieClip { knie: 0.3 };
        let (mut a, mut b) = (Adaa::default(), Adaa1::default());
        // die erste Stufe kennt ihr Knie noch nicht: einmal rechnen, dann vergleichen
        a.schritt(&k, 0.0);
        b.schritt(&k, 0.0);
        for i in 0..2000 {
            let x = 1.8 * (i as f64 * 0.013).sin();
            assert_eq!(a.schritt(&k, x), b.schritt(&k, x));
        }
        // wanderndes Knie: kein Ausreißer, das Ergebnis bleibt zwischen den beiden Kennlinien
        let mut a = Adaa::default();
        for i in 0..4000 {
            let knie = i as f64 / 4000.0;
            let x = 1.5 * (i as f64 * 0.0009).sin() + 1.0e-5 * (i as f64 * 0.37).sin();
            let y = a.schritt(&KnieClip { knie }, x);
            assert!(y.abs() <= 1.0 + 1e-9 && (y - KnieClip { knie }.f(x)).abs() < 0.02, "Ausreißer bei {i}: x = {x}, y = {y}");
        }
    }

    #[test]
    fn auffuellen_verzoegert_um_genau_n_samples() {
        for n in [0usize, 1, 5, 31] {
            let mut a = Auffuellen::neu(n);
            let aus: Vec<f64> = (0..64).map(|i| a.schritt(i as f64 + 1.0)).collect();
            for (i, v) in aus.iter().enumerate() {
                assert_eq!(*v, if i < n { 0.0 } else { (i - n) as f64 + 1.0 }, "n = {n}, i = {i}");
            }
        }
    }

    #[test]
    fn latenz_je_stufe() {
        let mut e = ClipEinstellung { ueberabtastung: ClipUeberabtastung::Aus, ..Default::default() };
        assert_eq!(latenz_samples(&e, 48_000.0), 0);
        let mut vorher = 0;
        for u in &ClipUeberabtastung::ALLE[1..] {
            e.ueberabtastung = *u;
            let lat = latenz_samples(&e, 48_000.0);
            assert!(lat > vorher, "{u:?}: {lat} nach {vorher}");
            assert_eq!(lat, kaskade_latenz(*u as usize, 48_000.0) + Wache::LATENZ);
            vorher = lat;
        }
    }
}
