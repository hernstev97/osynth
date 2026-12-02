//! Samples vorhören (OSY-20 / 0289): ein Klick in der Leiste spielt eine Datei an, auf Wunsch
//! im Projekttempo, im Takt-Raster des Projekts und als Schleife (nur bei echten Loops).
//!
//! * Steuerungs-Seite ([`Vorhoerer`]): dekodiert, rechnet auf die Engine-Rate um und dehnt
//!   (Projekttempo, mit `osynth-stretch`) in einem eigenen Hintergrund-Thread. Der fertige
//!   Puffer geht über den Ring an den Kern. Ein neuer Auftrag bricht den laufenden ab.
//! * Kern-Seite ([`KernVorhoeren`]): spielt nur aus dem fertigen Puffer, ohne Reservierung,
//!   und mischt **hinter dem Master, vor dem Ausgangsschutz** ein. Schutz, Kopfhörer-Deckel und
//!   Ausgangspegel gelten also auch fürs Vorhören. Ein ersetztes oder gestopptes Sample wird
//!   über einen Block ausgeblendet (kein Knacken), der Puffer geht als Müll zurück.
//! * Im Takt mitspielen: Läuft der Transport und `im_takt` ist aktiv, wartet der Puffer auf
//!   die nächste Zählzeit (Schlag) und setzt phasengenau zum Takt ein. Bei Cycle-Sprüngen oder
//!   Positionswechseln richtet sich der Loop wieder am Raster aus, ohne zu driften.
use crate::gemeinsam::{Anzeige, Muell, VonKern};
use crate::zeit::Zeitachse;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};

/// Vorhör-Lautstärke ab Start (Entwurf „B Baum“: −12 dB).
pub const STANDARD_PEGEL_DB: f64 = -12.0;

/// Kurze Einblende (Samples) beim Einsetzen mitten im Puffer, verhindert Knacken.
const EINBLEND_SAMPLES: u16 = 64;

/// Stretch-Modus beim Sample-Vorhören im Projekttempo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VorhoerModus {
    /// Wie beim Import automatisch aus der Audioanalyse vorschlagen.
    #[default]
    Auto,
    /// Perkussives Material / Drums („Rhythmisch“).
    Rhythmisch,
    /// Tonales Material („Tonal“).
    Tonal,
}

/// Auftrag an den Hintergrund-Thread zum Vorbereiten eines Samples.
#[derive(Clone, Debug)]
pub(crate) struct VorhoerAuftrag {
    pub pfad: PathBuf,
    pub quell_tempo: Option<f64>,
    pub projekt_tempo: f64,
    pub loop_an: bool,
    pub im_takt: bool,
    pub modus: VorhoerModus,
    pub start_anteil: f64,
}

/// Zeitachsen-Kontext eines Blocks für das Raster-gebundene Vorhören im Audio-Thread.
#[derive(Clone, Copy)]
pub(crate) struct VorhoerRaster<'a> {
    pub spielt: bool,
    pub zeit: &'a Zeitachse,
    pub stuecke: &'a [(usize, i64, usize)],
    pub latenz: i64,
    pub spiel_start: i64,
}

/// Fertig dekodiertes (und ggf. gedehntes) Sample für den Kern.
pub(crate) struct VorhoerPuffer {
    pub id: u64,
    pub l: Vec<f32>,
    pub r: Vec<f32>,
    pub pos: usize,
    pub loop_an: bool,
    pub im_takt: bool,
    /// Länge des Loops in Schlägen (4/4: z. B. 4, 8, 16), wenn `im_takt`
    pub schlaege: f64,
    /// Wartet bei laufendem Transport auf die nächste Zählzeit
    pub wartet: bool,
    /// Restliche Samples einer kurzen Anti-Knack-Einblende
    pub einblend_rest: u16,
    /// Letztes bekanntes Ende eines Zeitachsen-Stücks (erkennt Sprünge/Cycle-Wechsel)
    pub letztes_s_ende: Option<i64>,
    /// Takt-Anker in Schlägen, an dem die Loop-Phase hängt
    pub anker_schlag: f64,
}

/// Steuerungs-Seite.
pub(crate) struct Vorhoerer {
    sr: u32,
    tx: mpsc::Sender<(u64, Result<Box<VorhoerPuffer>, String>)>,
    rx: mpsc::Receiver<(u64, Result<Box<VorhoerPuffer>, String>)>,
    naechste: u64,
    /// laufender Auftrag (0 = keiner) und seine Datei
    laufend: u64,
    pfad: Option<PathBuf>,
    abbrechen: Arc<AtomicBool>,
}

impl Vorhoerer {
    pub fn neu(sr: u32) -> Vorhoerer {
        let (tx, rx) = mpsc::channel();
        Vorhoerer { sr, tx, rx, naechste: 1, laufend: 0, pfad: None, abbrechen: Arc::new(AtomicBool::new(false)) }
    }

    /// Neuen Auftrag starten. Dekodieren und Dehnen laufen im Hintergrund-Thread.
    pub fn starten(&mut self, auftrag: VorhoerAuftrag) {
        self.abbrechen.store(true, Ordering::Relaxed);
        let abbrechen = Arc::new(AtomicBool::new(false));
        self.abbrechen = abbrechen.clone();
        let id = self.naechste;
        self.naechste += 1;
        self.laufend = id;
        self.pfad = Some(auftrag.pfad.clone());
        let tx = self.tx.clone();
        let sr = self.sr;
        let gestartet = std::thread::Builder::new().name("osynth-vorhoeren".into()).spawn(move || {
            if let Some(e) = vorbereiten(&auftrag, sr, id, &abbrechen) {
                let _ = tx.send((id, e));
            }
        });
        if let Err(e) = gestartet {
            let _ = self.tx.send((id, Err(format!("Vorhören: {e}"))));
        }
    }

    /// Stopp: Auftrag abbrechen. Der Kern blendet aus, sobald er [`ZuKern::Vorhoeren`] (None) bekommt.
    pub fn stoppen(&mut self) {
        self.abbrechen.store(true, Ordering::Relaxed);
        self.laufend = 0;
        self.pfad = None;
    }

    /// Fertige Aufträge abholen: für den Kern (`Ok`) oder als Fehlermeldung (`Err`).
    pub fn abholen(&mut self) -> Vec<Result<Box<VorhoerPuffer>, String>> {
        let mut v = Vec::new();
        while let Ok((id, e)) = self.rx.try_recv() {
            if id != self.laufend {
                continue; // überholt
            }
            if e.is_err() {
                self.laufend = 0;
                self.pfad = None;
            }
            v.push(e);
        }
        v
    }

    /// Datei, die gerade geladen wird oder klingt.
    pub fn aktuell(&self, anzeige: &Anzeige) -> Option<PathBuf> {
        if self.laufend == 0 || anzeige.vorhoer_fertig.load(Ordering::Acquire) == self.laufend {
            return None;
        }
        self.pfad.clone()
    }

    /// Fortschritt (0…1) und Warte-Zustand des laufenden Auftrags.
    pub fn zustand(&self, anzeige: &Anzeige) -> (Option<f32>, bool) {
        if self.laufend == 0 || anzeige.vorhoer_fertig.load(Ordering::Acquire) == self.laufend {
            return (None, false);
        }
        if anzeige.vorhoer_aktiv_id.load(Ordering::Acquire) != self.laufend {
            return (None, false);
        }
        let wartet = anzeige.vorhoer_wartet.load(Ordering::Relaxed);
        let p = anzeige.vorhoer_pos.lesen();
        let pos = if !wartet && p.is_finite() && p >= 0.0 { Some(p.clamp(0.0, 1.0)) } else { None };
        (pos, wartet)
    }
}

/// Dekodieren, umrechnen, dehnen, exakte Loop-Länge einhalten. `None` = abgebrochen.
fn vorbereiten(a: &VorhoerAuftrag, sr: u32, id: u64, abbrechen: &AtomicBool) -> Option<Result<Box<VorhoerPuffer>, String>> {
    let roh = match crate::samples::dekodieren(&a.pfad) {
        Ok(r) => r,
        Err(e) => return Some(Err(format!("Vorhören: {e}"))),
    };
    if abbrechen.load(Ordering::Relaxed) {
        return None;
    }
    let l = crate::samples::umrechnen(&roh.kanaele[0], roh.rate, sr);
    let r = match roh.kanaele.get(1) {
        Some(k) => crate::samples::umrechnen(k, roh.rate, sr),
        None => l.clone(),
    };
    if abbrechen.load(Ordering::Relaxed) {
        return None;
    }
    let orig_sek = l.len() as f64 / sr.max(1) as f64;
    let projekt_tempo = if a.projekt_tempo.is_finite() && a.projekt_tempo > 1.0 { a.projekt_tempo } else { 120.0 };
    let qt = a.quell_tempo.filter(|q| q.is_finite() && *q > 1.0);
    let zf = qt.map(|q| q / projekt_tempo).unwrap_or(1.0);
    let [mut l, mut r] = if (zf - 1.0).abs() > 1e-6 { dehnen([l, r], sr, zf, a.modus, abbrechen)? } else { [l, r] };

    // Schlagzahl für Raster-Sync bestimmen und gedehnte Pufferlänge exakt auf die Taktlänge bringen
    let mut schlaege = 0.0f64;
    if a.im_takt {
        let basis_tempo = qt.unwrap_or(projekt_tempo);
        let roh_schlaege = orig_sek * basis_tempo / 60.0;
        let gerundet = roh_schlaege.round();
        schlaege = if gerundet >= 1.0 && (roh_schlaege - gerundet).abs() <= 0.3 { gerundet } else { roh_schlaege.max(1.0) };
        let soll_len = (schlaege * 60.0 / projekt_tempo * sr as f64).round() as usize;
        // Stretch-Engines liefern teils ±einige Dutzend Samples Überhang: auf die exakte Rasterlänge
        // anpassen, damit der Loop ohne Drift einrastet.
        if soll_len > 0 && (l.len() as i64 - soll_len as i64).abs() <= (soll_len / 20).max(128) as i64 {
            l.resize(soll_len, 0.0);
            r.resize(soll_len, 0.0);
        }
    }

    // Stretch kann Werte außerhalb liefern, nie NaN durchlassen (der Schutz fängt den Rest)
    let sauber = |mut v: Vec<f32>| {
        for x in v.iter_mut() {
            if !x.is_finite() {
                *x = 0.0;
            }
        }
        v
    };
    let l = sauber(l);
    let r = sauber(r);
    let len = l.len().min(r.len());
    let start_anteil = if a.start_anteil.is_finite() { a.start_anteil.clamp(0.0, 0.999) } else { 0.0 };
    let pos = if len > 0 && start_anteil > 0.0 { ((len as f64 * start_anteil).round() as usize).min(len - 1) } else { 0 };
    let im_takt = a.im_takt && schlaege > 0.0 && len > 0 && pos == 0;
    let einblend_rest = if pos > 0 { EINBLEND_SAMPLES } else { 0 };

    Some(Ok(Box::new(VorhoerPuffer {
        id,
        l,
        r,
        pos,
        loop_an: a.loop_an && len > 0,
        im_takt,
        schlaege,
        wartet: im_takt,
        einblend_rest,
        letztes_s_ende: None,
        anker_schlag: 0.0,
    })))
}

#[cfg(feature = "stretch")]
fn dehnen(e: [Vec<f32>; 2], sr: u32, zf: f64, vorgabe: VorhoerModus, abbrechen: &AtomicBool) -> Option<[Vec<f32>; 2]> {
    let modus = match vorgabe {
        VorhoerModus::Rhythmisch => osynth_stretch::StretchModus::Rhythmisch,
        VorhoerModus::Tonal => osynth_stretch::StretchModus::Tonal,
        VorhoerModus::Auto => {
            let analyse = [
                e[0][..e[0].len().min(sr as usize * 30)].to_vec(),
                e[1][..e[1].len().min(sr as usize * 30)].to_vec(),
            ];
            osynth_stretch::modus_vorschlag(&analyse, sr)
        }
    };
    osynth_stretch::rendern(&e, sr, modus, zf, 0.0, &|| abbrechen.load(Ordering::Relaxed))
}

/// Ohne Stretch-Bibliotheken (Diagnose-Builds): Originaltempo.
#[cfg(not(feature = "stretch"))]
fn dehnen(e: [Vec<f32>; 2], _sr: u32, _zf: f64, _vorgabe: VorhoerModus, _abbrechen: &AtomicBool) -> Option<[Vec<f32>; 2]> {
    Some(e)
}

/// Kern-Seite: reserviert nichts, gibt Puffer über den Rückweg frei.
pub(crate) struct KernVorhoeren {
    laeuft: Option<Box<VorhoerPuffer>>,
    /// ersetzt oder gestoppt: wird im nächsten Block ausgeblendet
    aus: Option<Box<VorhoerPuffer>>,
    pegel: f32,
    pegel_ziel: f32,
}

impl KernVorhoeren {
    pub fn neu() -> KernVorhoeren {
        let p = osynth_modell::db_zu_faktor(STANDARD_PEGEL_DB) as f32;
        KernVorhoeren { laeuft: None, aus: None, pegel: p, pegel_ziel: p }
    }

    /// Nachricht aus der Steuerung (`ZuKern::Vorhoeren`).
    pub fn setzen(&mut self, neu: Option<Box<VorhoerPuffer>>, anzeige: &Anzeige, muell: &mut impl FnMut(VonKern)) {
        if let Some(alt) = self.laeuft.take() {
            if alt.wartet {
                // Noch gar nicht erklungen: sofort entsorgen statt auszublenden
                if neu.is_none() {
                    anzeige.vorhoer_fertig.store(alt.id, Ordering::Release);
                }
                muell(VonKern::Muell(Muell::Vorhoeren(alt)));
            } else if let Some(aelter) = self.aus.replace(alt) {
                anzeige.vorhoer_fertig.store(aelter.id, Ordering::Release);
                muell(VonKern::Muell(Muell::Vorhoeren(aelter)));
            }
        }
        self.laeuft = neu;
    }

    pub fn loop_setzen(&mut self, an: bool) {
        if let Some(v) = self.laeuft.as_mut() {
            v.loop_an = an && !v.l.is_empty();
        }
    }

    pub fn pegel_setzen(&mut self, faktor: f32) {
        self.pegel_ziel = if faktor.is_finite() { faktor.clamp(0.0, 2.0) } else { 0.0 };
    }

    /// Auf den Ausgang addieren (vor dem Ausgangsschutz). Reserviert nichts.
    pub fn mischen(
        &mut self,
        n: usize,
        aus_l: &mut [f32],
        aus_r: &mut [f32],
        raster: Option<VorhoerRaster<'_>>,
        anzeige: &Anzeige,
        muell: &mut impl FnMut(VonKern),
    ) {
        if self.laeuft.is_none() && self.aus.is_none() {
            self.pegel = self.pegel_ziel;
            anzeige.vorhoer_aktiv_id.store(0, Ordering::Relaxed);
            anzeige.vorhoer_wartet.store(false, Ordering::Relaxed);
            anzeige.vorhoer_pos.setzen(-1.0);
            return;
        }
        let d = 1.0 / n.max(1) as f32;
        let (p0, p1) = (self.pegel, self.pegel_ziel);

        let mut fertig = false;
        if let Some(v) = self.laeuft.as_mut() {
            let vlen = v.l.len().min(v.r.len());
            if vlen == 0 {
                fertig = true;
            } else if v.im_takt
                && let Some(r) = raster
                && r.spielt
                && !r.stuecke.is_empty()
            {
                fertig = mischen_im_takt(v, vlen, n, aus_l, aus_r, r, p0, p1, d);
            } else {
                // Transport steht (oder kein Raster-Sync): sofort losspielen
                if v.wartet {
                    v.wartet = false;
                    v.letztes_s_ende = None;
                }
                fertig = mischen_frei(v, vlen, 0, n, aus_l, aus_r, p0, p1, d);
            }
        }
        if fertig && let Some(v) = self.laeuft.take() {
            anzeige.vorhoer_fertig.store(v.id, Ordering::Release);
            muell(VonKern::Muell(Muell::Vorhoeren(v)));
        }

        if let Some(v) = self.aus.take() {
            let vlen = v.l.len().min(v.r.len());
            if vlen > 0 && !v.wartet {
                let mut pos = v.pos;
                for i in 0..n {
                    if pos >= vlen {
                        if v.loop_an {
                            pos = 0;
                        } else {
                            break;
                        }
                    }
                    let g = p0 * (1.0 - (i + 1) as f32 * d);
                    aus_l[i] += v.l[pos] * g;
                    aus_r[i] += v.r[pos] * g;
                    pos += 1;
                }
            }
            if self.laeuft.is_none() {
                anzeige.vorhoer_fertig.store(v.id, Ordering::Release);
            }
            muell(VonKern::Muell(Muell::Vorhoeren(v)));
        }

        self.pegel = p1;
        if let Some(v) = self.laeuft.as_deref() {
            let vlen = v.l.len().min(v.r.len());
            let frac = if v.wartet || vlen == 0 { -1.0 } else { (v.pos % vlen) as f32 / vlen as f32 };
            anzeige.vorhoer_wartet.store(v.wartet, Ordering::Relaxed);
            anzeige.vorhoer_pos.setzen(frac);
            anzeige.vorhoer_aktiv_id.store(v.id, Ordering::Release);
        } else {
            anzeige.vorhoer_aktiv_id.store(0, Ordering::Release);
            anzeige.vorhoer_wartet.store(false, Ordering::Relaxed);
            anzeige.vorhoer_pos.setzen(-1.0);
        }
    }
}

/// Frei laufend (One-Shot oder Loop bei stehendem Transport) in `[off .. off + len)`.
/// Gibt `true` zurück, wenn der Puffer zu Ende ist.
#[allow(clippy::too_many_arguments)]
fn mischen_frei(
    v: &mut VorhoerPuffer,
    vlen: usize,
    off: usize,
    len: usize,
    aus_l: &mut [f32],
    aus_r: &mut [f32],
    p0: f32,
    p1: f32,
    d: f32,
) -> bool {
    for k in 0..len {
        if v.pos >= vlen {
            if v.loop_an {
                v.pos = 0;
            } else {
                return true;
            }
        }
        let i = off + k;
        let mut g = p0 + (p1 - p0) * (i + 1) as f32 * d;
        if v.einblend_rest > 0 {
            let anteil = (EINBLEND_SAMPLES - v.einblend_rest + 1) as f32 / EINBLEND_SAMPLES as f32;
            g *= anteil;
            v.einblend_rest -= 1;
        }
        aus_l[i] += v.l[v.pos] * g;
        aus_r[i] += v.r[v.pos] * g;
        v.pos += 1;
    }
    !v.loop_an && v.pos >= vlen
}

/// Raster-gebunden bei laufendem Transport: setzt an der nächsten Zählzeit (Schlag) ein und
/// hält die Loop-Phase am Takt-Raster fest (auch über Cycle-Sprünge und Tempo-Änderungen).
#[allow(clippy::too_many_arguments)]
fn mischen_im_takt(
    v: &mut VorhoerPuffer,
    vlen: usize,
    n: usize,
    aus_l: &mut [f32],
    aus_r: &mut [f32],
    r: VorhoerRaster<'_>,
    p0: f32,
    p1: f32,
    d: f32,
) -> bool {
    for &(off, s0, len) in r.stuecke {
        if off >= n || len == 0 {
            continue;
        }
        let len = len.min(n - off);
        let s_hoer = (s0 - r.latenz).max(r.spiel_start);
        let mut k0 = 0usize;

        if v.wartet {
            let Some((rel_off, b_hit)) = naechste_zaehlzeit(r.zeit, s_hoer, len) else {
                continue;
            };
            v.wartet = false;
            k0 = rel_off;
            if v.loop_an {
                // Phasengenau zum Takt: Beat 2 des Loops liegt auf Beat 2 des Projekttakts
                let takt = r.zeit.takt_bei(b_hit + 1e-6);
                v.anker_schlag = takt.anfang;
                let rel_b = (b_hit - v.anker_schlag).rem_euclid(v.schlaege);
                v.pos = ((rel_b / v.schlaege) * vlen as f64).round() as usize % vlen;
                v.einblend_rest = if v.pos > 0 { EINBLEND_SAMPLES } else { 0 };
            } else {
                v.anker_schlag = b_hit;
                v.pos = 0;
                v.einblend_rest = 0;
            }
            v.letztes_s_ende = Some(s_hoer + k0 as i64);
        } else if v.letztes_s_ende != Some(s_hoer) && v.loop_an {
            // Transport-Sprung (Cycle-Wrap oder Springen): Phase wieder genau aufs Raster setzen
            let b_now = r.zeit.schlag(s_hoer);
            let rel_b = (b_now - v.anker_schlag).rem_euclid(v.schlaege);
            v.pos = ((rel_b / v.schlaege) * vlen as f64).round() as usize % vlen;
            v.einblend_rest = EINBLEND_SAMPLES;
        }

        for k in k0..len {
            if v.pos >= vlen {
                if v.loop_an {
                    // Beim Umbruch an der Zeitachse ausrichten, damit sich Rundungsfehler nie aufsummieren
                    let b_wrap = r.zeit.schlag(s_hoer + k as i64);
                    let rel_b = (b_wrap - v.anker_schlag).rem_euclid(v.schlaege);
                    v.pos = if rel_b < 0.05 || (v.schlaege - rel_b) < 0.05 {
                        0
                    } else {
                        ((rel_b / v.schlaege) * vlen as f64).round() as usize % vlen
                    };
                } else {
                    return true;
                }
            }
            let i = off + k;
            let mut g = p0 + (p1 - p0) * (i + 1) as f32 * d;
            if v.einblend_rest > 0 {
                let anteil = (EINBLEND_SAMPLES - v.einblend_rest + 1) as f32 / EINBLEND_SAMPLES as f32;
                g *= anteil;
                v.einblend_rest -= 1;
            }
            aus_l[i] += v.l[v.pos] * g;
            aus_r[i] += v.r[v.pos] * g;
            v.pos += 1;
        }
        v.letztes_s_ende = Some(s_hoer + len as i64);
        if !v.loop_an && v.pos >= vlen {
            return true;
        }
    }
    false
}

/// Sucht die früheste Zählzeit (Schlag) im Sample-Intervall `[s0, s0 + len)`.
/// Gibt `(offset_im_stueck, schlag)` zurück. Reserviert nichts.
fn naechste_zaehlzeit(zeit: &Zeitachse, s0: i64, len: usize) -> Option<(usize, f64)> {
    let s1 = s0 + len as i64;
    let b0 = zeit.schlag(s0);
    let mut t = zeit.takt(zeit.takt_bei(b0).nummer - 1);
    // Höchstens 4 Takte prüfen (reicht auch bei extremen Tempi/Blockgrößen)
    for _ in 0..4 {
        let zz = t.zaehlzeit();
        for k in 0..t.taktart.zaehler.max(1) as usize {
            let b = t.anfang + k as f64 * zz;
            let s = zeit.sample(b);
            if s >= s1 {
                return None;
            }
            if s >= s0 {
                return Some(((s - s0) as usize, b));
            }
        }
        t = zeit.takt(t.nummer + 1);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn puffer(id: u64, n: usize, wert: f32) -> Box<VorhoerPuffer> {
        Box::new(VorhoerPuffer {
            id,
            l: vec![wert; n],
            r: vec![wert; n],
            pos: 0,
            loop_an: false,
            im_takt: false,
            schlaege: 0.0,
            wartet: false,
            einblend_rest: 0,
            letztes_s_ende: None,
            anker_schlag: 0.0,
        })
    }

    #[test]
    fn spielt_ersetzt_und_blendet_aus() {
        let a = Anzeige::default();
        let mut k = KernVorhoeren::neu();
        k.pegel_setzen(1.0);
        let mut muell = Vec::new();
        let mut m = |x: VonKern| muell.push(x);
        k.setzen(Some(puffer(1, 100, 0.5)), &a, &mut m);
        let (mut l, mut r) = ([0f32; 64], [0f32; 64]);
        k.mischen(64, &mut l, &mut r, None, &a, &mut m);
        assert!(l[63] > 0.49 && l[63] <= 0.5, "{}", l[63]);
        // ersetzen: alter blendet über den nächsten Block aus, neuer spielt
        k.setzen(Some(puffer(2, 1000, 0.25)), &a, &mut m);
        let (mut l, mut r) = ([0f32; 36], [0f32; 36]);
        k.mischen(36, &mut l, &mut r, None, &a, &mut m);
        assert!((l[35] - 0.25).abs() < 1e-6, "Ende des Blocks nur noch der neue: {}", l[35]);
        assert!(l[0] > 0.7, "Anfang noch mit dem alten: {}", l[0]);
        assert_eq!(a.vorhoer_fertig.load(Ordering::Relaxed), 0, "der neue läuft noch");
        // bis zum Ende: fertig gemeldet
        for _ in 0..40 {
            let (mut l, mut r) = ([0f32; 32], [0f32; 32]);
            k.mischen(32, &mut l, &mut r, None, &a, &mut m);
        }
        assert_eq!(a.vorhoer_fertig.load(Ordering::Relaxed), 2);
        drop(m);
        assert_eq!(muell.len(), 2, "beide Puffer als Müll zurück");
    }

    /// Loop bei stehendem Transport: wiederholt endlos, bis `loop_setzen(false)` oder Stopp.
    #[test]
    fn loop_wiederholt_und_stoppt_bei_aus() {
        let a = Anzeige::default();
        let mut k = KernVorhoeren::neu();
        k.pegel_setzen(1.0);
        let mut p = puffer(5, 100, 0.5);
        p.loop_an = true;
        let mut muell = Vec::new();
        let mut m = |x: VonKern| muell.push(x);
        k.setzen(Some(p), &a, &mut m);
        for _ in 0..10 {
            let (mut l, mut r) = ([0f32; 64], [0f32; 64]);
            k.mischen(64, &mut l, &mut r, None, &a, &mut m);
            assert!((l[63] - 0.5).abs() < 1e-6);
        }
        assert_eq!(a.vorhoer_fertig.load(Ordering::Relaxed), 0, "Loop läuft noch");
        // Loop ausschalten → spielt den laufenden Durchgang zu Ende und meldet fertig
        k.loop_setzen(false);
        for _ in 0..4 {
            let (mut l, mut r) = ([0f32; 64], [0f32; 64]);
            k.mischen(64, &mut l, &mut r, None, &a, &mut m);
        }
        assert_eq!(a.vorhoer_fertig.load(Ordering::Relaxed), 5);
    }

    /// Im Takt bei laufendem Transport: wartet auf die nächste Zählzeit und richtet sich
    /// phasengenau zum Takt aus (Beat 2 des Loops liegt exakt auf Beat 2 des Projekts).
    #[test]
    fn im_takt_wartet_auf_naechsten_schlag_und_bleibt_im_raster() {
        let zeit = Zeitachse::neu(48_000.0, 120.0); // 1 Schlag = 24000 Samples, 1 Takt = 96000
        let a = Anzeige::default();
        let mut k = KernVorhoeren::neu();
        k.pegel_setzen(1.0);
        // 1-Takt-Loop (96000 Samples): deutlicher Impuls auf jedem Schlag (0, 24000, 48000, 72000)
        // mit unterschiedlichem Wert (1.0, 0.75, 0.5, 0.25), damit die Phase prüfbar ist!
        let mut sig = vec![0.0f32; 96_000];
        for (beat, amp) in [(0usize, 1.0f32), (1, 0.75), (2, 0.5), (3, 0.25)] {
            for j in 0..200 {
                sig[beat * 24_000 + j] = amp;
            }
        }
        let p = Box::new(VorhoerPuffer {
            id: 9,
            l: sig.clone(),
            r: sig,
            pos: 0,
            loop_an: true,
            im_takt: true,
            schlaege: 4.0,
            wartet: true,
            einblend_rest: 0,
            letztes_s_ende: None,
            anker_schlag: 0.0,
        });
        let mut m = |_: VonKern| {};
        k.setzen(Some(p), &a, &mut m);

        // Transport steht mitten zwischen Schlag 0 und Schlag 1 (Sample 12000)
        let mut gesamt = Vec::new();
        let mut s = 12_000i64;
        while s < 120_000 {
            let n = 128usize;
            let stuecke = [(0usize, s, n)];
            let raster = VorhoerRaster { spielt: true, zeit: &zeit, stuecke: &stuecke, latenz: 0, spiel_start: 0 };
            let (mut l, mut r) = ([0f32; 128], [0f32; 128]);
            k.mischen(n, &mut l, &mut r, Some(raster), &a, &mut m);
            gesamt.extend_from_slice(&l);
            s += n as i64;
        }
        // Vor Schlag 1 (Sample 24000, Index 12000) muss es komplett still sein (wartet)
        assert!(gesamt[..12_000].iter().all(|&x| x == 0.0), "vor Schlag 1 darf nichts klingen");
        // Auf Schlag 1 (Index 12000): Beat 2 des Loops (Amplitude 0,75, mit kurzer Einblende nach 64 Samples voll da)
        assert!((gesamt[12_000 + 80] - 0.75).abs() < 1e-4, "Schlag 1: {}", gesamt[12_000 + 80]);
        // Auf Schlag 2 (Sample 48000, Index 36000): Beat 3 des Loops (0,5)
        assert!((gesamt[36_000 + 10] - 0.5).abs() < 1e-4, "Schlag 2: {}", gesamt[36_000 + 10]);
        // Auf Takt 2 Beat 1 (Sample 96000, Index 84000): Umbruch genau auf Beat 1 des Loops (1,0)!
        assert!((gesamt[84_000] - 1.0).abs() < 1e-4, "Takt 2 Beat 1: {}", gesamt[84_000]);
    }

    /// NaN aus dem Vorhören (an Dekodieren vorbei eingelegt) erreicht den Ausgang nie: der
    /// Ausgangsschutz greift, auch bei gestopptem Transport.
    #[test]
    fn schutz_greift_bei_nan() {
        use crate::kern::{Frist, KernOptionen};
        use crate::steuerung::{SteuerOptionen, paar};
        let opt = SteuerOptionen {
            kern: KernOptionen { frist: Frist::Fest(1_000_000_000), eingaenge: 0, ausgang_db: 0.0, einblenden: false, klick: false, kopfhoerer: true, deckel_db: -12.0, schutz_grenze_db: crate::SCHUTZ_GRENZE_STANDARD_DB, auto_mithoeren: true },
            aufnahme_ordner: None,
            lautheit: false,
            aufnahme_korrektur: 0,
        };
        let (mut st, mut kern) = paar(48000, opt);
        let p = osynth_modell::Projekt::neu("Vorhören", 120.0);
        st.projekt(&p, &|_: &osynth_modell::SampleVerweis| PathBuf::from("/nicht/da.wav"));
        st.warten(std::time::Duration::from_secs(5)).unwrap();
        let (mut l, mut r) = (vec![0f32; 128], vec![0f32; 128]);
        kern.prozess(128, &[], &[], &mut l, &mut r);
        let mut v = puffer(3, 4800, 0.25);
        v.l[300] = f32::NAN;
        kern.vorhoeren_einlegen(v);
        let mut alle = Vec::new();
        for _ in 0..10 {
            kern.prozess(128, &[], &[], &mut l, &mut r);
            alle.extend_from_slice(&l);
            alle.extend_from_slice(&r);
        }
        assert!(alle.iter().all(|x| x.is_finite()), "NaN am Ausgang");
        assert!(alle[..128].iter().any(|x| *x != 0.0), "vor dem NaN klingt es");
        assert!(alle[(2 * 256)..].iter().all(|x| *x == 0.0), "nach dem NaN stumm");
        st.pflegen();
        assert!(matches!(st.status().schutz, crate::Schutz::Ausgeloest { .. }));
    }

    #[test]
    fn stopp_meldet_fertig() {
        let a = Anzeige::default();
        let mut k = KernVorhoeren::neu();
        let mut m = |_: VonKern| {};
        k.setzen(Some(puffer(7, 10_000, 0.5)), &a, &mut m);
        let (mut l, mut r) = ([0f32; 64], [0f32; 64]);
        k.mischen(64, &mut l, &mut r, None, &a, &mut m);
        k.setzen(None, &a, &mut m);
        let (mut l, mut r) = ([0f32; 64], [0f32; 64]);
        k.mischen(64, &mut l, &mut r, None, &a, &mut m);
        assert_eq!(l[63], 0.0);
        assert_eq!(a.vorhoer_fertig.load(Ordering::Relaxed), 7);
        let (mut l, mut r) = ([0f32; 64], [0f32; 64]);
        k.mischen(64, &mut l, &mut r, None, &a, &mut m);
        assert!(l.iter().all(|x| *x == 0.0));
    }
}
