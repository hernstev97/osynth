//! Automation in der Engine (OSY-21): Kurven aus `osynth_modell::automation` abspielen.
//!
//! ## Aufbau
//! Die Steuerung übersetzt die Automation eines Kanals in eine [`AutoKanal`]-Liste (nur Kurven
//! mit Punkten, nur wenn der Modus nicht „Aus“ ist) und gibt sie wie eine Clip-Liste an den
//! Audio-Thread: beim Neuaufbau im Graphen, sonst als `ZuKern::Automation`. Die alte Liste geht
//! als Müll zurück. Im Audio-Thread wird nur gelesen und nachgeschlagen, nichts reserviert.
//!
//! ## Auswertung
//! * **Lautstärke, Pan, Stumm, Sends** ([`kanal_mischen`]): Der Block wird in Stücke von
//!   [`SCHRITT`] Samples geteilt. Je Stück gilt der Kurvenwert an dessen Ende, dazwischen läuft
//!   wie bisher eine lineare Rampe. Kurven folgen so ohne Zipper-Geräusche, ein Sprung (auch
//!   Stumm) ist nach höchstens [`SCHRITT`] Samples vollzogen und knackt nicht. Ohne Automation
//!   bleibt es bei einem Stück je Block, der Klang ist bitgleich wie vorher.
//! * **Plugin-Parameter** ([`AutoKanal::parameter`]): Ereignisse mit Sample-Versatz im Block,
//!   auf einem Raster von [`PARAM_SCHRITT`] Samples und nur, wenn sich der Wert ändert. Sprünge
//!   bekommen ein eigenes Ereignis genau an ihrem Sample.
//!
//! ## Latenzausgleich
//! Die Quellen laufen dem Gehörten um die Latenz der Plugins voraus, und an jeder Stelle im
//! Graphen ist das Signal unterschiedlich alt: am Fader eines Kanals um die Latenz seiner Kette
//! und seiner Zuflüsse, vor einem Gerät um alles, was davor liegt. Der Graph merkt sich dieses
//! Alter (`RtKanal::auto_verz`, `RtGeraet::auto_verz`). Die [`Zeitspur`] weiß, welche Stelle der
//! Zeitachse zu welchem Zeitpunkt aus den Quellen kam (auch über Start, Stop, Sprünge und den
//! Cycle hinweg). Eine Kurve wird also immer an der Stelle gelesen, zu der das Signal gehört,
//! das gerade am Fader bzw. am Plugin anliegt. Schläge und Samples rechnet nur die `Zeitachse` um.
//!
//! ## Halten
//! Bewegt der Nutzer einen Regler (oder schreibt Touch, Latch, Write), meldet die Oberfläche das
//! Ziel mit `Befehl::AutomationHalten`. Gehaltene Kurven fehlen in der Liste, dann gilt der
//! Wert des Reglers aus dem Modell bzw. das, was der Nutzer am Plugin dreht.
use crate::gemeinsam::{MAX_BLOCK, ZuKern, schieben};
use crate::graph::{Graph, Layout};
use crate::zeit::Zeitachse;
use osynth_ipc::Ev;
use osynth_modell::{Automation, AutomationsZiel, Kanal, Kurvenform, Projekt, Punkt, Skala, db_zu_faktor};
use std::collections::HashMap;
use std::sync::atomic::Ordering;

/// Länge eines Stücks beim Mischen mit Automation, Samples (0,33 ms bei 48 kHz)
pub(crate) const SCHRITT: usize = 16;
/// Raster der Parameter-Ereignisse, Samples (1,3 ms bei 48 kHz)
pub(crate) const PARAM_SCHRITT: usize = 64;
/// Höchstens so viele Parameter-Ereignisse je Gerät und Block aus der Automation (der Rest der
/// 256 Plätze bleibt für Noten und Regler). Bei mehr wird das Raster für diesen Block gröber.
const PARAM_BUDGET: usize = 96;
/// Kleinere Änderungen eines Parameters werden nicht gesendet
const PARAM_SCHWELLE: f64 = 1e-7;

/// Identisch zu `punkte.partition_point(|p| p.schlag <= schlag)`, nutzt aber einen monotonen
/// Hinweis-Index `hint` für O(1)-Treffer bei fortlaufender Wiedergabe.
#[inline]
fn index_bei(punkte: &[Punkt], schlag: f64, hint: &mut usize) -> usize {
    let n = punkte.len();
    let mut h = (*hint).min(n);
    if h == 0 || punkte[h - 1].schlag <= schlag {
        for _ in 0..4 {
            if h == n || punkte[h].schlag > schlag {
                *hint = h;
                return h;
            }
            h += 1;
        }
        // Weiter vorn: binäre Suche nur im Rest `h..n`
        let i = h + punkte[h..].partition_point(|p| p.schlag <= schlag);
        *hint = i;
        return i;
    }
    let i = punkte[..h].partition_point(|p| p.schlag <= schlag);
    *hint = i;
    i
}

/// Bitgleich zu `osynth_modell::automation::wert_bei`, mit O(1)-Cursor-Hinweis.
#[inline]
fn wert_bei_mit_idx(punkte: &[Punkt], schlag: f64, hint: &mut usize) -> Option<f64> {
    let n = punkte.len();
    if n == 0 {
        return None;
    }
    let i = index_bei(punkte, schlag, hint);
    if i == 0 {
        return Some(punkte[0].wert);
    }
    if i == n {
        return Some(punkte[n - 1].wert);
    }
    let (a, b) = (&punkte[i - 1], &punkte[i]);
    let t = (schlag - a.schlag) / (b.schlag - a.schlag);
    Some(a.wert + (b.wert - a.wert) * a.form.anteil(t))
}

/// Bitgleich zu `osynth_modell::automation::sprung_in`, mit O(1)-Cursor-Hinweis.
#[inline]
fn sprung_in_mit_idx(punkte: &[Punkt], von: f64, bis: f64, hint: &mut usize) -> Option<(f64, f64)> {
    let n = punkte.len();
    let mut i = index_bei(punkte, von, hint);
    while i < n && punkte[i].schlag <= bis {
        let s = punkte[i].schlag;
        let mut j = i;
        while j + 1 < n && punkte[j + 1].schlag == s {
            j += 1;
        }
        let danach = punkte[j].wert;
        let davor = match i.checked_sub(1).map(|v| &punkte[v]) {
            Some(v) => v.wert + (punkte[i].wert - v.wert) * v.form.anteil(1.0),
            None => punkte[i].wert,
        };
        if danach != davor {
            return Some((s, danach));
        }
        i = j + 1;
    }
    None
}

/// Liefert `Some(wert)`, wenn `punkte` auf dem gesamten geschlossenen Intervall `[b_min, b_max]`
/// streng konstant und sprungfrei ist (in O(1) über den monotonen Hinweis `hint`).
#[inline]
fn kurve_konstant_wert(punkte: &[Punkt], b_min: f64, b_max: f64, hint: &mut usize) -> Option<f64> {
    let n = punkte.len();
    if n == 0 {
        return None;
    }
    if n == 1 {
        return Some(punkte[0].wert);
    }
    let i = index_bei(punkte, b_min, hint);
    if i == 0 {
        return (b_max < punkte[0].schlag).then_some(punkte[0].wert);
    }
    if i == n {
        return Some(punkte[n - 1].wert);
    }
    // `punkte[i - 1].schlag <= b_min < punkte[i].schlag`. Liegt `b_max` strikt vor `punkte[i]`,
    // gibt es weder Knick noch Sprung in `(b_min, b_max]`.
    if b_max < punkte[i].schlag && (punkte[i - 1].wert == punkte[i].wert || punkte[i - 1].form == Kurvenform::Sprung) {
        Some(punkte[i - 1].wert)
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum RtZiel {
    Lautstaerke,
    Pan,
    Stumm,
    /// Index in `RtKanal::sends`
    Send(usize),
    /// Gerät der Kette (Index) und Parameter-ID des Plugins
    Parameter { geraet: usize, param_id: u32 },
}

pub(crate) struct RtKurve {
    pub ziel: RtZiel,
    pub punkte: Box<[Punkt]>,
    /// zuletzt an das Plugin gesendeter Wert (NaN = noch keiner)
    letzter: f64,
    /// monotoner Such-Hinweis in `punkte`
    last_idx: usize,
}

/// Automation eines Kanals für den Audio-Thread.
pub(crate) struct AutoKanal {
    /// Erst Mischkurven, danach Parameterkurven nach `geraet` gruppiert (`param_bereiche`).
    pub kurven: Vec<RtKurve>,
    laut: Option<usize>,
    pan: Option<usize>,
    stumm: Option<usize>,
    /// je Send des Kanals (wie `RtKanal::sends`) die Kurve
    sends: Box<[Option<usize>]>,
    /// je Geräte-Index der Kette der Bereich `(start, end)` in `kurven` (O(1)-Nachschlag)
    param_bereiche: Box<[(usize, usize)]>,
    /// Lautstärke, Pan, Stumm oder ein Send ist automatisiert: in Stücken mischen
    pub mischt: bool,
    /// Mindestens eine Plugin-/Geräte-Parameterkurve aktiv (O(1)-Abbruch in `parameter`)
    hat_param: bool,
}

impl AutoKanal {
    /// Baut `param_bereiche` für nach `geraet` sortierte Parameterkurven am Ende von `kurven`.
    fn param_bereiche_bauen(kurven: &mut [RtKurve], misch_len: usize) -> Box<[(usize, usize)]> {
        let param_slice = &mut kurven[misch_len..];
        if param_slice.is_empty() {
            return Box::new([]);
        }
        param_slice.sort_by_key(|k| match k.ziel {
            RtZiel::Parameter { geraet, param_id } => (geraet, param_id),
            _ => (usize::MAX, 0),
        });
        let max_g = param_slice
            .iter()
            .filter_map(|k| match k.ziel {
                RtZiel::Parameter { geraet, .. } => Some(geraet),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        let mut bereiche = vec![(0usize, 0usize); max_g + 1];
        let mut idx = misch_len;
        while idx < kurven.len() {
            let RtZiel::Parameter { geraet, .. } = kurven[idx].ziel else {
                idx += 1;
                continue;
            };
            let start = idx;
            while idx < kurven.len() && matches!(kurven[idx].ziel, RtZiel::Parameter { geraet: g, .. } if g == geraet) {
                idx += 1;
            }
            bereiche[geraet] = (start, idx);
        }
        bereiche.into_boxed_slice()
    }

    #[inline]
    fn wert(&self, k: Option<usize>, schlag: f64) -> Option<f64> {
        osynth_modell::automation::wert_bei(&self.kurven[k?].punkte, schlag)
    }

    /// Prüft in O(1) über die monotonen Hinweise, ob alle Mischkurven (`laut`, `pan`, `stumm`,
    /// `sends`) auf dem gesamten geschlossenen Intervall `[b_min, b_max]` streng konstant sind.
    #[inline]
    fn mischkurven_konstant(&mut self, b_min: f64, b_max: f64) -> bool {
        if let Some(k) = self.laut {
            let kv = &mut self.kurven[k];
            if kurve_konstant_wert(&kv.punkte, b_min, b_max, &mut kv.last_idx).is_none() {
                return false;
            }
        }
        if let Some(k) = self.pan {
            let kv = &mut self.kurven[k];
            if kurve_konstant_wert(&kv.punkte, b_min, b_max, &mut kv.last_idx).is_none() {
                return false;
            }
        }
        if let Some(k) = self.stumm {
            let kv = &mut self.kurven[k];
            if kurve_konstant_wert(&kv.punkte, b_min, b_max, &mut kv.last_idx).is_none() {
                return false;
            }
        }
        for &opt in self.sends.iter() {
            if let Some(k) = opt {
                let kv = &mut self.kurven[k];
                if kurve_konstant_wert(&kv.punkte, b_min, b_max, &mut kv.last_idx).is_none() {
                    return false;
                }
            }
        }
        true
    }

    /// Fader als linearer Faktor
    #[inline]
    pub fn fader(&self, schlag: f64) -> Option<f32> {
        self.wert(self.laut, schlag).map(pegel_faktor)
    }

    /// Pan −1…+1
    #[inline]
    pub fn pan(&self, schlag: f64) -> Option<f32> {
        self.wert(self.pan, schlag).map(|w| Skala::Pan.natuerlich(w) as f32)
    }

    /// Stumm durch die Kurve (ohne Kurve `false`)
    #[inline]
    pub fn stumm(&self, schlag: f64) -> bool {
        self.wert(self.stumm, schlag).is_some_and(|w| w >= 0.5)
    }

    /// Pegel des Sends `i` als linearer Faktor
    #[inline]
    pub fn send(&self, i: usize, schlag: f64) -> Option<f32> {
        self.wert(self.sends.get(i).copied().flatten(), schlag).map(pegel_faktor)
    }

    /// Parameter-Ereignisse für das Gerät `geraet` in diesem Block (`n` Samples) an `ev` hängen.
    /// `verz` = Alter des Signals vor dem Gerät in Samples (Latenzausgleich).
    pub fn parameter(&mut self, geraet: usize, verz: usize, n: usize, spur: &Zeitspur, zeit: &Zeitachse, ev: &mut Vec<Ev>) {
        if !self.hat_param || n == 0 {
            return;
        }
        let Some(&(start, end)) = self.param_bereiche.get(geraet) else {
            return;
        };
        let anzahl = end - start;
        if anzahl == 0 {
            return;
        }
        let mut schritt = PARAM_SCHRITT;
        while (n / schritt + 2) * anzahl > PARAM_BUDGET && schritt < MAX_BLOCK {
            schritt *= 2;
        }
        let uhr = spur.block_uhr - verz as i64;
        // Stetigen Block einmal je Gerät bestimmen (O(1) für alle flachen Kurven;
        // kein Stack-Array auf dem Schnellpfad!)
        let stetig = spur.bereich_stetig(uhr, uhr + (n - 1) as i64);
        let mut erste_bewegt: Option<usize> = None;
        if let Some((p0, p1, laeuft)) = stetig {
            let b0 = zeit.schlag(p0);
            let b1 = if laeuft && p1 != p0 { zeit.schlag(p1) } else { b0 };
            let (b_min, b_max) = if b0 <= b1 { (b0, b1) } else { (b1, b0) };
            for (idx, k) in self.kurven[start..end].iter_mut().enumerate() {
                let RtZiel::Parameter { param_id, .. } = k.ziel else { continue };
                if let Some(w) = kurve_konstant_wert(&k.punkte, b_min, b_max, &mut k.last_idx) {
                    if !((w - k.letzter).abs() <= PARAM_SCHWELLE) {
                        let e = Ev {
                            offset: 0,
                            kind: osynth_ipc::EV_PARAM,
                            flags: osynth_ipc::EV_FLAG_AUTOMATION,
                            param_id,
                            value: w,
                            ..Default::default()
                        };
                        if schieben(ev, e) {
                            k.letzter = w;
                        }
                    }
                } else {
                    erste_bewegt = Some(start + idx);
                    break;
                }
            }
            if erste_bewegt.is_none() {
                return;
            }
        }
        let ab = erste_bewegt.unwrap_or(start);
        Self::parameter_bewegt(&mut self.kurven[ab..end], uhr, n, schritt, stetig, spur, zeit, ev);
    }

    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn parameter_bewegt(
        kurven: &mut [RtKurve],
        uhr: i64,
        n: usize,
        schritt: usize,
        stetig: Option<(i64, i64, bool)>,
        spur: &Zeitspur,
        zeit: &Zeitachse,
        ev: &mut Vec<Ev>,
    ) {
        let (b_min, b_max, p0_stetig, s0_stetig) = if let Some((p0, p1, laeuft)) = stetig {
            let b0 = zeit.schlag(p0);
            let b1 = if laeuft && p1 != p0 { zeit.schlag(p1) } else { b0 };
            let (lo, hi) = if b0 <= b1 { (b0, b1) } else { (b1, b0) };
            (lo, hi, p0, b0)
        } else {
            (f64::NAN, f64::NAN, 0, 0.0)
        };

        const MAX_SCHRITTE: usize = MAX_BLOCK / PARAM_SCHRITT + 2;
        let raster_p0 = if stetig.is_some() { p0_stetig } else { spur.bei(uhr) };
        let raster_s0 = if stetig.is_some() { s0_stetig } else { zeit.schlag(raster_p0) };
        let mut raster_stuecke = [(0usize, 0usize, 0usize, 0i64, 0.0f64); MAX_SCHRITTE];
        let mut raster_n = 0usize;
        let mut j0 = 0usize;
        loop {
            let j1 = (j0 + schritt).min(n);
            let je = if j1 < n { j1 } else { n - 1 };
            if je > j0 {
                let pe = if let Some((p0, _, laeuft)) = stetig {
                    if laeuft { p0 + je as i64 } else { p0 }
                } else {
                    spur.bei(uhr + je as i64)
                };
                let se = zeit.schlag(pe);
                raster_stuecke[raster_n] = (j0, j1, je, pe, se);
                raster_n += 1;
            }
            if j1 >= n {
                break;
            }
            j0 = j1;
        }

        for k in kurven.iter_mut() {
            let RtZiel::Parameter { param_id, .. } = k.ziel else { continue };
            if stetig.is_some()
                && let Some(w) = kurve_konstant_wert(&k.punkte, b_min, b_max, &mut k.last_idx)
            {
                if !((w - k.letzter).abs() <= PARAM_SCHWELLE) {
                    let e = Ev {
                        offset: 0,
                        kind: osynth_ipc::EV_PARAM,
                        flags: osynth_ipc::EV_FLAG_AUTOMATION,
                        param_id,
                        value: w,
                        ..Default::default()
                    };
                    if schieben(ev, e) {
                        k.letzter = w;
                    }
                }
                continue;
            }
            let mut melden = |letzter: &mut f64, off: usize, wert: f64| {
                if !((wert - *letzter).abs() <= PARAM_SCHWELLE) {
                    let e = Ev {
                        offset: off as u32,
                        kind: osynth_ipc::EV_PARAM,
                        flags: osynth_ipc::EV_FLAG_AUTOMATION,
                        param_id,
                        value: wert,
                        ..Default::default()
                    };
                    if schieben(ev, e) {
                        *letzter = wert;
                    }
                }
            };
            let mut p0 = raster_p0;
            let mut s0 = raster_s0;
            if let Some(w) = wert_bei_mit_idx(&k.punkte, s0, &mut k.last_idx) {
                melden(&mut k.letzter, 0, w);
            }
            for &(j0, j1, je, pe, se) in &raster_stuecke[..raster_n] {
                if pe - p0 == (je - j0) as i64
                    && let Some((s, danach)) = sprung_in_mit_idx(&k.punkte, s0, se, &mut k.last_idx)
                {
                    let off = j0 + (zeit.sample(s) - p0).clamp(0, (je - j0) as i64) as usize;
                    melden(&mut k.letzter, off, danach);
                }
                if j1 < n
                    && let Some(w) = wert_bei_mit_idx(&k.punkte, se, &mut k.last_idx)
                {
                    melden(&mut k.letzter, j1, w);
                }
                p0 = pe;
                s0 = se;
            }
        }
    }

    /// Der Block ging nicht an das Plugin (fehlt, umgangen, zu spät): Werte beim nächsten Mal
    /// erneut senden.
    pub fn parameter_verworfen(&mut self, geraet: usize) {
        if let Some(&(start, end)) = self.param_bereiche.get(geraet) {
            for k in &mut self.kurven[start..end] {
                k.letzter = f64::NAN;
            }
        }
    }
}

#[inline]
fn pegel_faktor(wert: f64) -> f32 {
    db_zu_faktor(Skala::Pegel.natuerlich(wert)) as f32
}

/// Fader, Pan, Sends und Ausgang des Kanals `i` für diesen Block: mit Automation in Stücken
/// von [`SCHRITT`] Samples für die Rampen, Messen/Abgriff/PDC/Bus-Addition aber nur EINMAL je Block.
pub(crate) fn kanal_mischen(g: &mut Graph, i: usize, n: usize, spur: &Zeitspur, zeit: &Zeitachse) {
    if n == 0 {
        return;
    }
    if g.kanaele[i].defekt || g.kanaele[i].auto.as_deref().is_none_or(|a| !a.mischt) {
        crate::kern::mischen(g, i, 0, n, None);
        return;
    }
    let uhr = spur.block_uhr - g.kanaele[i].auto_verz as i64;
    let stetig = spur.bereich_stetig(uhr, uhr + n as i64 - 1);

    // Schnellpfad für konstante Automationsabschnitte: wenn der Block keinen Zeitsprung enthält,
    // alle Mischkurven im Intervall konstant sind und keine Rampe aktiv ist, genügt ein Stück.
    if n > SCHRITT
        && !g.ohne_rampe
        && let Some((p0, p1, laeuft)) = stetig
    {
        let b0 = zeit.schlag(p0);
        let b1 = if laeuft && p1 != p0 { zeit.schlag(p1) } else { b0 };
        let (b_min, b_max) = if b0 <= b1 { (b0, b1) } else { (b1, b0) };
        let konstant = {
            let k = &mut g.kanaele[i];
            let auto = k.auto.as_deref_mut().expect("oben geprüft");
            if auto.mischkurven_konstant(b_min, b_max) {
                let st = &k.steuer;
                let fader = auto.fader(b1).unwrap_or_else(|| st.faktor.lesen());
                let pan = auto.pan(b1).unwrap_or_else(|| st.pan.lesen());
                let auto_stumm = auto.stumm(b1);
                let (pl, pr) = crate::zeit::pan_faktoren(pan, st.mono.load(Ordering::Relaxed));
                let stumm = st.stumm_haupt.load(Ordering::Relaxed) || auto_stumm;
                let ziel = if stumm { [0.0, 0.0] } else { [fader * pl, fader * pr] };
                let sends_konstant = k.sends.iter().enumerate().all(|(si, s)| {
                    let sz = if s.steuer.stumm.load(Ordering::Relaxed) || auto_stumm {
                        0.0
                    } else {
                        auto.send(si, b1).unwrap_or_else(|| s.steuer.faktor.lesen()) * if s.vor_fader { 1.0 } else { fader }
                    };
                    s.glatt == sz
                });
                k.glatt == ziel && sends_konstant
            } else {
                false
            }
        };
        if konstant {
            crate::kern::mischen(g, i, 0, n, Some(b1));
            return;
        }
    }

    // Bewegte Automation: 16-Sample-Rampen für Sends & Fader/Pan in kompakten 32-Chunk-Batches
    // (≤ 512 Samples, winziger Stack-Fußabdruck ohne 5-KB-Memset), Messen (5 Atomics),
    // Sidechain-Abgriff nach Fader, Ausgangs-PDC und Bus-Summierung aber nur EINMAL je Block!
    let ohne_rampe = g.ohne_rampe;
    let Graph { kanaele, abgriffe, .. } = g;
    let (vor, ab_i) = kanaele.split_at_mut(i);
    let (k, nach) = ab_i.split_first_mut().expect("gültiger Kanalindex");
    let Some(auto) = k.auto.as_deref_mut() else {
        return;
    };

    const BATCH_CHUNKS: usize = 32; // deckt Blöcke bis 512 Samples in genau einem Batch ab
    const BATCH_SAMPLES: usize = BATCH_CHUNKS * SCHRITT;

    let st = &k.steuer;
    let st_faktor = st.faktor.lesen();
    let st_pan = st.pan.lesen();
    let st_mono = st.mono.load(Ordering::Relaxed);
    let st_stumm_haupt = st.stumm_haupt.load(Ordering::Relaxed);
    let (def_pl, def_pr) = if auto.pan.is_some_and(|ki| !auto.kurven[ki].punkte.is_empty()) {
        (0.0, 0.0)
    } else {
        crate::zeit::pan_faktoren(st_pan, st_mono)
    };

    let mut batch_a = 0usize;
    while batch_a < n {
        let batch_b = (batch_a + BATCH_SAMPLES).min(n);
        let batch_n = batch_b - batch_a;
        let n_chunks = batch_n.div_ceil(SCHRITT);
        let mut schlag_arr = [0.0f64; BATCH_CHUNKS];
        let (b_min, b_max) = if let Some((p0, _, laeuft)) = stetig {
            if !laeuft {
                let b0 = zeit.schlag(p0);
                schlag_arr[..n_chunks].fill(b0);
                (b0, b0)
            } else {
                let pa = p0 + batch_a as i64;
                let ba = zeit.schlag(pa);
                for (ci, slot) in schlag_arr[..n_chunks].iter_mut().enumerate() {
                    let b = (batch_a + (ci + 1) * SCHRITT).min(batch_b);
                    *slot = zeit.schlag(p0 + b as i64 - 1);
                }
                let bb = schlag_arr[n_chunks - 1];
                if ba <= bb { (ba, bb) } else { (bb, ba) }
            }
        } else {
            for (ci, slot) in schlag_arr[..n_chunks].iter_mut().enumerate() {
                let b = (batch_a + (ci + 1) * SCHRITT).min(batch_b);
                *slot = zeit.schlag(spur.bei(uhr + b as i64 - 1));
            }
            (f64::NAN, f64::NAN)
        };
        let kann_konstant = stetig.is_some();

        // 1. Fader je Stück (spart powf/exp bei fehlender oder konstanter Kurve)
        let mut fader_arr = [st_faktor; BATCH_CHUNKS];
        let mut fader_konst = true;
        if let Some(ki) = auto.laut {
            let kv = &mut auto.kurven[ki];
            if kann_konstant
                && let Some(w) = kurve_konstant_wert(&kv.punkte, b_min, b_max, &mut kv.last_idx)
            {
                fader_arr[..n_chunks].fill(pegel_faktor(w));
            } else {
                fader_konst = false;
                for (ci, slot) in fader_arr[..n_chunks].iter_mut().enumerate() {
                    if let Some(w) = wert_bei_mit_idx(&kv.punkte, schlag_arr[ci], &mut kv.last_idx) {
                        *slot = pegel_faktor(w);
                    }
                }
            }
        }

        // 2. Auto-Stumm je Stück
        let mut stumm_arr = [false; BATCH_CHUNKS];
        let mut stumm_konst = true;
        if let Some(ki) = auto.stumm {
            let kv = &mut auto.kurven[ki];
            if kann_konstant
                && let Some(w) = kurve_konstant_wert(&kv.punkte, b_min, b_max, &mut kv.last_idx)
            {
                stumm_arr[..n_chunks].fill(w >= 0.5);
            } else {
                stumm_konst = false;
                for (ci, slot) in stumm_arr[..n_chunks].iter_mut().enumerate() {
                    if let Some(w) = wert_bei_mit_idx(&kv.punkte, schlag_arr[ci], &mut kv.last_idx) {
                        *slot = w >= 0.5;
                    }
                }
            }
        }

        // 3. Pan je Stück (spart cos/sin bei fehlender oder konstanter Kurve)
        let mut pan_l_arr = [def_pl; BATCH_CHUNKS];
        let mut pan_r_arr = [def_pr; BATCH_CHUNKS];
        if let Some(ki) = auto.pan {
            let kv = &mut auto.kurven[ki];
            if kann_konstant
                && let Some(w) = kurve_konstant_wert(&kv.punkte, b_min, b_max, &mut kv.last_idx)
            {
                let (pl, pr) = crate::zeit::pan_faktoren(Skala::Pan.natuerlich(w) as f32, st_mono);
                pan_l_arr[..n_chunks].fill(pl);
                pan_r_arr[..n_chunks].fill(pr);
            } else {
                for ci in 0..n_chunks {
                    if let Some(w) = wert_bei_mit_idx(&kv.punkte, schlag_arr[ci], &mut kv.last_idx) {
                        let (pl, pr) = crate::zeit::pan_faktoren(Skala::Pan.natuerlich(w) as f32, st_mono);
                        pan_l_arr[ci] = pl;
                        pan_r_arr[ci] = pr;
                    }
                }
            }
        }

        // 4. Sends (lesen alle das unveränderte Vor-Fader-`k.buf[batch_a..batch_b]`)
        for (si, s) in k.sends.iter_mut().enumerate() {
            let s_stumm = s.steuer.stumm.load(Ordering::Relaxed);
            let s_faktor = s.steuer.faktor.lesen();
            let send_ki = auto.sends.get(si).copied().flatten();
            let (send_konst_val, send_kurve_konst) = if let Some(ki) = send_ki {
                let kv = &mut auto.kurven[ki];
                if kann_konstant
                    && let Some(w) = kurve_konstant_wert(&kv.punkte, b_min, b_max, &mut kv.last_idx)
                {
                    (pegel_faktor(w), true)
                } else {
                    (s_faktor, false)
                }
            } else {
                (s_faktor, true)
            };

            let z = if s.ziel < i { &mut vor[s.ziel] } else { &mut nach[s.ziel - i - 1] };
            let ganz_konst = s_stumm || (stumm_konst && send_kurve_konst && (s.vor_fader || fader_konst));
            if ganz_konst {
                let ziel = if s_stumm || stumm_arr[0] {
                    0.0
                } else {
                    send_konst_val * if s.vor_fader { 1.0 } else { fader_arr[0] }
                };
                if ohne_rampe || s.glatt == ziel {
                    s.glatt = ziel;
                    if let Some(v) = s.verz.as_mut() {
                        let [zl, zr] = &mut z.buf;
                        v.rampe_durch_addieren(
                            &k.buf[0][batch_a..batch_b],
                            &k.buf[1][batch_a..batch_b],
                            &mut zl[batch_a..batch_b],
                            &mut zr[batch_a..batch_b],
                            ziel,
                            ziel,
                        );
                    } else {
                        crate::zeit::rampe_addieren(&k.buf[0][batch_a..batch_b], &mut z.buf[0][batch_a..batch_b], ziel, ziel);
                        crate::zeit::rampe_addieren(&k.buf[1][batch_a..batch_b], &mut z.buf[1][batch_a..batch_b], ziel, ziel);
                    }
                    continue;
                }
            }

            // Send bewegt sich (oder Rampe schwingt ein): 16-Sample-Stücke, bei verzögertem Send verschmolzen
            for ci in 0..n_chunks {
                let a = batch_a + ci * SCHRITT;
                let b = (a + SCHRITT).min(batch_b);
                let ziel = if s_stumm || stumm_arr[ci] {
                    0.0
                } else {
                    let raw = if send_kurve_konst {
                        send_konst_val
                    } else if let Some(ki) = send_ki {
                        let kv = &mut auto.kurven[ki];
                        wert_bei_mit_idx(&kv.punkte, schlag_arr[ci], &mut kv.last_idx).map(pegel_faktor).unwrap_or(s_faktor)
                    } else {
                        s_faktor
                    };
                    raw * if s.vor_fader { 1.0 } else { fader_arr[ci] }
                };
                if ohne_rampe {
                    s.glatt = ziel;
                }
                if let Some(v) = s.verz.as_mut() {
                    let [zl, zr] = &mut z.buf;
                    v.rampe_durch_addieren(&k.buf[0][a..b], &k.buf[1][a..b], &mut zl[a..b], &mut zr[a..b], s.glatt, ziel);
                } else {
                    crate::zeit::rampe_addieren(&k.buf[0][a..b], &mut z.buf[0][a..b], s.glatt, ziel);
                    crate::zeit::rampe_addieren(&k.buf[1][a..b], &mut z.buf[1][a..b], s.glatt, ziel);
                }
                s.glatt = ziel;
            }
        }

        // 5. Fader & Pan in 16-Sample-Stücken direkt auf `k.buf[batch_a..batch_b]`
        for ci in 0..n_chunks {
            let a = batch_a + ci * SCHRITT;
            let b = (a + SCHRITT).min(batch_b);
            let stumm = st_stumm_haupt || stumm_arr[ci];
            let ziel = if stumm { [0.0, 0.0] } else { [fader_arr[ci] * pan_l_arr[ci], fader_arr[ci] * pan_r_arr[ci]] };
            if ohne_rampe {
                k.glatt = ziel;
            }
            crate::zeit::rampe_anwenden(&mut k.buf[0][a..b], k.glatt[0], ziel[0]);
            crate::zeit::rampe_anwenden(&mut k.buf[1][a..b], k.glatt[1], ziel[1]);
            k.glatt = ziel;
        }

        batch_a = batch_b;
    }

    // 6. Messen, Nach-Fader-Abgriff, Ausgangs-PDC und Bus-Addition EINMAL je Block
    k.steuer.messen(&k.buf[0][..n], &k.buf[1][..n]);
    if let Some(ai) = k.abgriff_nach_fader {
        let z = &mut abgriffe[ai].buf;
        z[0][..n].copy_from_slice(&k.buf[0][..n]);
        z[1][..n].copy_from_slice(&k.buf[1][..n]);
    }
    if let Some(v) = k.aus_verz.as_mut() {
        let [l, r] = &mut k.buf;
        v.durch(&mut l[..n], &mut r[..n]);
    }
    if let Some(zi) = k.ziel {
        let z = if zi < i { &mut vor[zi] } else { &mut nach[zi - i - 1] };
        for c in 0..2 {
            for (dst, &src) in z.buf[c][..n].iter_mut().zip(&k.buf[c][..n]) {
                *dst += src;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Zeitspur
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default)]
struct Abschnitt {
    /// Uhr (Samples seit Start des Kerns), ab der der Abschnitt gilt
    uhr: i64,
    /// Sample der Zeitachse bei `uhr`
    pos: i64,
    /// läuft mit (Wiedergabe) oder steht
    laeuft: bool,
}

const SPUR_LAENGE: usize = 128;

/// Welche Stelle der Zeitachse wann aus den Quellen kam. Ein neuer Abschnitt entsteht nur an
/// einer Unstetigkeit (Start, Stop, Sprung, Cycle), der Ring reicht also weit zurück.
pub(crate) struct Zeitspur {
    ring: [Abschnitt; SPUR_LAENGE],
    /// Index des neuesten Abschnitts
    kopf: usize,
    anzahl: usize,
    /// Uhr am Anfang des nächsten Blocks
    uhr: i64,
    /// Uhr am Anfang des laufenden Blocks
    pub block_uhr: i64,
}

impl Zeitspur {
    pub fn neu() -> Zeitspur {
        Zeitspur { ring: [Abschnitt::default(); SPUR_LAENGE], kopf: 0, anzahl: 0, uhr: 0, block_uhr: 0 }
    }

    fn eintragen(&mut self, uhr: i64, pos: i64, laeuft: bool) {
        if self.anzahl > 0 {
            let l = self.ring[self.kopf];
            let erwartet = if l.laeuft { l.pos + (uhr - l.uhr) } else { l.pos };
            if l.laeuft == laeuft && erwartet == pos {
                return;
            }
            self.kopf = (self.kopf + 1) % SPUR_LAENGE;
        }
        self.ring[self.kopf] = Abschnitt { uhr, pos, laeuft };
        self.anzahl = (self.anzahl + 1).min(SPUR_LAENGE);
    }

    /// Block mit `n` Samples eintragen. `stuecke` = (Versatz im Block, Sample der Zeitachse,
    /// Länge) der Wiedergabe; leer = der Transport steht bei `pos`.
    pub fn block(&mut self, n: usize, stuecke: &[(usize, i64, usize)], pos: i64) {
        self.block_uhr = self.uhr;
        if stuecke.is_empty() {
            self.eintragen(self.uhr, pos, false);
        }
        for &(off, s0, _) in stuecke {
            self.eintragen(self.uhr + off as i64, s0, true);
        }
        self.uhr += n as i64;
    }

    /// Sample der Zeitachse, das zur Uhr `uhr` aus den Quellen kam.
    #[inline]
    pub fn bei(&self, uhr: i64) -> i64 {
        let mut i = self.kopf;
        for k in 0..self.anzahl {
            let a = &self.ring[i];
            // der älteste Abschnitt gilt auch für alles davor
            if a.uhr <= uhr || k + 1 == self.anzahl {
                return if a.laeuft { a.pos + (uhr - a.uhr) } else { a.pos };
            }
            i = (i + SPUR_LAENGE - 1) % SPUR_LAENGE;
        }
        0
    }

    /// Prüft in einem Nachschlag, ob `[uhr_a, uhr_b]` (mit `uhr_a <= uhr_b`) vollständig in
    /// demselben stetigen Abschnitt liegt. Liefert `Some((pos_a, pos_b, laeuft))` oder `None`.
    #[inline]
    pub fn bereich_stetig(&self, uhr_a: i64, uhr_b: i64) -> Option<(i64, i64, bool)> {
        let mut i = self.kopf;
        for k in 0..self.anzahl {
            let a = &self.ring[i];
            if a.uhr <= uhr_b || k + 1 == self.anzahl {
                if a.uhr <= uhr_a || k + 1 == self.anzahl {
                    let pa = if a.laeuft { a.pos + (uhr_a - a.uhr) } else { a.pos };
                    let pb = if a.laeuft { a.pos + (uhr_b - a.uhr) } else { a.pos };
                    return Some((pa, pb, a.laeuft));
                }
                return None;
            }
            i = (i + SPUR_LAENGE - 1) % SPUR_LAENGE;
        }
        Some((0, 0, false))
    }
}

// ---------------------------------------------------------------------------
// Steuerung
// ---------------------------------------------------------------------------

/// Seite der Steuerung: übersetzt die Automation der Kanäle und merkt sich, was beim Kern liegt.
#[derive(Default)]
pub(crate) struct AutoSteuerung {
    /// Automation je Kanal-ID, mit der die Liste beim Kern gebaut wurde
    stand: HashMap<String, Automation>,
    /// (Kanal-ID, Ziel): wird gerade von Hand geführt, die Kurve wirkt nicht
    gehalten: Vec<(String, AutomationsZiel)>,
    /// `gehalten` hat sich geändert, alle Kanäle neu übersetzen
    neu: bool,
}

fn kanaele(p: &Projekt) -> impl Iterator<Item = (&str, &Kanal)> {
    p.kanaele_mit_id()
}

impl AutoSteuerung {
    /// `Befehl::AutomationHalten`. Liefert, ob sich etwas geändert hat.
    pub fn halten(&mut self, ziele: Vec<(String, AutomationsZiel)>) -> bool {
        if self.gehalten == ziele {
            return false;
        }
        self.gehalten = ziele;
        self.neu = true;
        true
    }

    #[inline]
    pub fn hat_neu(&self) -> bool {
        self.neu
    }

    #[inline]
    fn ist_gehalten(&self, id: &str, ziel: &AutomationsZiel) -> bool {
        self.gehalten.iter().any(|(kid, z)| kid == id && z == ziel)
    }

    fn wirkt(&self, id: &str, k: &Kanal, ziel: &AutomationsZiel) -> bool {
        k.automation.modus.liest()
            && k.automation.kurve(ziel).is_some_and(|c| !c.punkte.is_empty())
            && !self.ist_gehalten(id, ziel)
    }

    /// Stumm-Taste des Kanals, wie sie für Solo-Regeln und Sends zählt: Mit wirksamer
    /// Stumm-Kurve bestimmt die Kurve (im Audio-Thread), die Taste zählt dann nicht.
    pub fn stumm_fest(&self, id: &str, k: &Kanal) -> bool {
        k.stumm && !self.wirkt(id, k, &AutomationsZiel::Stumm)
    }

    fn uebersetzen(&self, id: &str, k: &Kanal, layout: &Layout) -> Option<Box<AutoKanal>> {
        if !k.automation.modus.liest() {
            return None;
        }
        let ki = *layout.index.get(id)?;
        let send_ids = layout.sends.get(ki)?;
        let mut misch_kurven: Vec<RtKurve> = Vec::new();
        let mut param_kurven: Vec<RtKurve> = Vec::new();
        let mut laut = None;
        let mut pan = None;
        let mut stumm = None;
        let mut sends = vec![None; send_ids.len()].into_boxed_slice();
        for c in &k.automation.kurven {
            if c.punkte.is_empty() || self.ist_gehalten(id, &c.ziel) {
                continue;
            }
            let mut punkte: Vec<Punkt> = c.punkte.iter().copied().filter(|p| p.schlag.is_finite() && p.wert.is_finite()).collect();
            punkte.sort_by(|x, y| x.schlag.total_cmp(&y.schlag));
            match &c.ziel {
                AutomationsZiel::Lautstaerke => {
                    laut = Some(misch_kurven.len());
                    misch_kurven.push(RtKurve { ziel: RtZiel::Lautstaerke, punkte: punkte.into_boxed_slice(), letzter: f64::NAN, last_idx: 0 });
                }
                AutomationsZiel::Pan => {
                    pan = Some(misch_kurven.len());
                    misch_kurven.push(RtKurve { ziel: RtZiel::Pan, punkte: punkte.into_boxed_slice(), letzter: f64::NAN, last_idx: 0 });
                }
                AutomationsZiel::Stumm => {
                    stumm = Some(misch_kurven.len());
                    misch_kurven.push(RtKurve { ziel: RtZiel::Stumm, punkte: punkte.into_boxed_slice(), letzter: f64::NAN, last_idx: 0 });
                }
                AutomationsZiel::Send { send } => {
                    // Sends ohne Weg im Graphen (Ziel fehlt, Schleife) haben nichts zu steuern
                    let Some(si) = send_ids.iter().position(|s| s == send) else { continue };
                    sends[si] = Some(misch_kurven.len());
                    misch_kurven.push(RtKurve { ziel: RtZiel::Send(si), punkte: punkte.into_boxed_slice(), letzter: f64::NAN, last_idx: 0 });
                }
                AutomationsZiel::Parameter { plugin, param } => {
                    let Some(&(kanal, geraet)) = layout.plugin_ort.get(plugin) else { continue };
                    if kanal != ki {
                        continue;
                    }
                    param_kurven.push(RtKurve {
                        ziel: RtZiel::Parameter { geraet, param_id: *param },
                        punkte: punkte.into_boxed_slice(),
                        letzter: f64::NAN,
                        last_idx: 0,
                    });
                }
            }
        }
        if misch_kurven.is_empty() && param_kurven.is_empty() {
            return None;
        }
        let mischt = !misch_kurven.is_empty();
        let hat_param = !param_kurven.is_empty();
        let misch_len = misch_kurven.len();
        misch_kurven.extend(param_kurven);
        let param_bereiche = AutoKanal::param_bereiche_bauen(&mut misch_kurven, misch_len);
        Some(Box::new(AutoKanal { kurven: misch_kurven, laut, pan, stumm, sends, param_bereiche, mischt, hat_param }))
    }

    /// Nach dem Bau eines Graphen: die Listen aller Kanäle hineinsetzen.
    pub fn einsetzen(&mut self, g: &mut Graph, layout: &Layout, p: &Projekt) {
        self.stand.clear();
        self.neu = false;
        for (id, k) in kanaele(p) {
            let Some(&ki) = layout.index.get(id) else { continue };
            g.kanaele[ki].auto = self.uebersetzen(id, k, layout);
            self.stand.insert(id.to_string(), k.automation.clone());
        }
    }

    /// Einzelnen Kanal neu übersetzen (Schnellpfad, wenn nur dessen Automation sich änderte).
    pub fn abgleichen_kanal(&mut self, id: &str, k: &Kanal, layout: &Layout, generation: u64) -> Option<ZuKern> {
        let &kanal = layout.index.get(id)?;
        let vorher = self.stand.get(id).is_some_and(|a| a.modus.liest() && a.kurven.iter().any(|c| !c.punkte.is_empty()));
        let liste = self.uebersetzen(id, k, layout);
        self.stand.insert(id.to_string(), k.automation.clone());
        (vorher || liste.is_some()).then_some(ZuKern::Automation { generation, kanal, liste })
    }

    /// Ohne Neuaufbau: Kanäle, deren Automation sich geändert hat, neu übersetzen. Liefert die
    /// Nachrichten für den Kern.
    pub fn abgleichen(&mut self, p: &Projekt, layout: &Layout, generation: u64) -> Vec<ZuKern> {
        let alle = std::mem::take(&mut self.neu);
        let mut aus = Vec::new();
        for (id, k) in kanaele(p) {
            if !alle && self.stand.get(id) == Some(&k.automation) {
                continue;
            }
            let Some(&kanal) = layout.index.get(id) else { continue };
            // nichts zu tun, wenn es vorher keine Liste gab und jetzt keine gibt
            let vorher = self.stand.get(id).is_some_and(|a| a.modus.liest() && a.kurven.iter().any(|c| !c.punkte.is_empty()));
            let liste = self.uebersetzen(id, k, layout);
            self.stand.insert(id.to_string(), k.automation.clone());
            if vorher || liste.is_some() || alle {
                aus.push(ZuKern::Automation { generation, kanal, liste });
            }
        }
        aus
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zeitspur_folgt_start_sprung_und_stop() {
        let mut z = Zeitspur::neu();
        // steht bei 1000
        z.block(256, &[], 1000);
        assert_eq!(z.bei(z.block_uhr + 100), 1000);
        // Wiedergabe ab 1000, zwei Blöcke
        z.block(256, &[(0, 1000, 256)], 0);
        z.block(256, &[(0, 1256, 256)], 0);
        assert_eq!(z.anzahl, 2, "stetige Wiedergabe ist ein Abschnitt");
        assert_eq!(z.bei(z.block_uhr + 10), 1266);
        // 200 Samples früher lief es schon: 1266 − 200
        assert_eq!(z.bei(z.block_uhr + 10 - 200), 1066);
        // noch früher stand der Transport
        assert_eq!(z.bei(z.block_uhr - 400), 1000);
        // Cycle: nach 100 Samples zurück auf 500
        z.block(256, &[(0, 1512, 100), (100, 500, 156)], 0);
        assert_eq!(z.bei(z.block_uhr + 99), 1611);
        assert_eq!(z.bei(z.block_uhr + 100), 500);
        assert_eq!(z.bei(z.block_uhr + 255), 655);
        // Stop bei 600: was verzögert noch unterwegs ist, gehört zu den alten Stellen
        z.block(256, &[], 600);
        assert_eq!(z.bei(z.block_uhr + 5), 600);
        assert_eq!(z.bei(z.block_uhr - 1), 655);
        // älter als alles im Ring: der älteste Abschnitt gilt
        assert_eq!(z.bei(-10_000), 1000);
    }

    #[test]
    fn zeitspur_ring_laeuft_ueber() {
        let mut z = Zeitspur::neu();
        for i in 0..1000i64 {
            // jeder Block springt
            z.block(64, &[(0, i * 1000, 64)], 0);
        }
        assert_eq!(z.anzahl, SPUR_LAENGE);
        assert_eq!(z.bei(z.block_uhr + 3), 999_003);
        assert_eq!(z.bei(z.block_uhr - 64 + 3), 998_003);
        // weit zurück: ältester Abschnitt im Ring, rückwärts gerechnet
        let alt = z.bei(z.block_uhr - 64 * 500);
        assert!(alt < 999_000 - 100 * 1000);
    }

    fn kurve(ziel: RtZiel, punkte: &[(f64, f64)]) -> RtKurve {
        RtKurve { ziel, punkte: punkte.iter().map(|&(s, w)| Punkt::neu(s, w)).collect(), letzter: f64::NAN, last_idx: 0 }
    }

    fn auto_param(mut kurven: Vec<RtKurve>) -> AutoKanal {
        let param_bereiche = AutoKanal::param_bereiche_bauen(&mut kurven, 0);
        let hat_param = !kurven.is_empty();
        AutoKanal { kurven, laut: None, pan: None, stumm: None, sends: Box::new([]), param_bereiche, mischt: false, hat_param }
    }

    #[test]
    fn parameter_ereignisse_zeitgenau() {
        let zeit = Zeitachse::neu(48000.0, 120.0);
        let mut spur = Zeitspur::neu();
        // Sprung 0,2 → 0,8 bei Schlag 1,01 = Sample 24240, danach Rampe bis Schlag 2 auf 0,0
        let k = kurve(RtZiel::Parameter { geraet: 1, param_id: 7 }, &[(0.0, 0.2), (1.01, 0.2), (1.01, 0.8), (2.0, 0.0)]);
        let mut a = auto_param(vec![k]);
        let mut ev: Vec<Ev> = Vec::with_capacity(256);
        let mut alle: Vec<(i64, f64)> = Vec::new();
        let mut pos = 0i64;
        for _ in 0..120 {
            spur.block(256, &[(0, pos, 256)], 0);
            ev.clear();
            // anderes Gerät: nichts
            a.parameter(0, 0, 256, &spur, &zeit, &mut ev);
            assert!(ev.is_empty());
            a.parameter(1, 0, 256, &spur, &zeit, &mut ev);
            for e in &ev {
                assert_eq!((e.kind, e.param_id, e.flags), (osynth_ipc::EV_PARAM, 7, osynth_ipc::EV_FLAG_AUTOMATION));
                alle.push((pos + e.offset as i64, e.value));
            }
            pos += 256;
        }
        assert_eq!(alle[0], (0, 0.2), "Anfangswert einmal");
        assert_eq!(alle[1], (24240, 0.8), "Sprung genau auf seinem Sample, dazwischen nichts");
        // danach fällt der Wert Schritt für Schritt, nie öfter als alle 64 Samples
        for w in alle[1..].windows(2) {
            assert!(w[1].0 - w[0].0 >= 16 && w[1].1 < w[0].1, "{w:?}");
        }
        assert!(alle.len() > 100);
        // mit 1000 Samples Alter des Signals kommt alles 1000 Samples später
        let mut spaet: Vec<(i64, f64)> = Vec::new();
        a.parameter_verworfen(1);
        let mut spur = Zeitspur::neu();
        let mut pos = 0i64;
        for _ in 0..120 {
            spur.block(256, &[(0, pos, 256)], 0);
            ev.clear();
            a.parameter(1, 1000, 256, &spur, &zeit, &mut ev);
            spaet.extend(ev.iter().map(|e| (pos + e.offset as i64, e.value)));
            pos += 256;
        }
        assert_eq!(spaet[1], (25240, 0.8));
    }

    #[test]
    fn viele_parameter_bleiben_im_budget() {
        let zeit = Zeitachse::neu(48000.0, 120.0);
        let mut spur = Zeitspur::neu();
        let kurven = (0..8).map(|i| kurve(RtZiel::Parameter { geraet: 0, param_id: i }, &[(0.0, 0.0), (64.0, 1.0)])).collect();
        let mut a = auto_param(kurven);
        let mut ev: Vec<Ev> = Vec::with_capacity(256);
        spur.block(4096, &[(0, 0, 4096)], 0);
        a.parameter(0, 0, 4096, &spur, &zeit, &mut ev);
        assert!(ev.len() <= PARAM_BUDGET + 8, "{}", ev.len());
        assert!(ev.len() >= 8 * 8, "jeder Parameter mehrmals je Block: {}", ev.len());
    }
}
