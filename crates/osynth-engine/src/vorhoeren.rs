//! Samples vorhören (OSY-20): ein Klick in der Leiste spielt eine Datei an, auf Wunsch im
//! Projekttempo (Ableton).
//!
//! * Steuerungs-Seite ([`Vorhoerer`]): dekodiert, rechnet auf die Engine-Rate um und dehnt
//!   (Projekttempo) in einem eigenen Hintergrund-Thread. Der fertige Puffer geht über den
//!   Ring an den Kern. Ein neuer Auftrag bricht den laufenden ab.
//! * Kern-Seite ([`KernVorhoeren`]): spielt nur aus dem fertigen Puffer, ohne Reservierung,
//!   und mischt **hinter dem Master, vor dem Ausgangsschutz** ein. Schutz, Kopfhörer-Deckel und
//!   Ausgangspegel gelten also auch fürs Vorhören. Ein ersetztes oder gestopptes Sample wird
//!   über einen Block ausgeblendet (kein Knacken), der Puffer geht als Müll zurück.
use crate::gemeinsam::{Anzeige, Muell, VonKern};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};

/// Vorhör-Lautstärke ab Start (Entwurf „B Baum“: −12 dB).
pub const STANDARD_PEGEL_DB: f64 = -12.0;

/// Fertig dekodiertes Sample für den Kern.
pub(crate) struct VorhoerPuffer {
    pub id: u64,
    pub l: Vec<f32>,
    pub r: Vec<f32>,
    pub pos: usize,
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

    /// Neuen Auftrag starten. `zeitfaktor` ≠ 1: auf diese Länge dehnen (Projekttempo).
    pub fn starten(&mut self, pfad: &Path, zeitfaktor: f64) {
        self.abbrechen.store(true, Ordering::Relaxed);
        let abbrechen = Arc::new(AtomicBool::new(false));
        self.abbrechen = abbrechen.clone();
        let id = self.naechste;
        self.naechste += 1;
        self.laufend = id;
        self.pfad = Some(pfad.to_path_buf());
        let tx = self.tx.clone();
        let sr = self.sr;
        let pfad = pfad.to_path_buf();
        let gestartet = std::thread::Builder::new().name("osynth-vorhoeren".into()).spawn(move || {
            if let Some(e) = vorbereiten(&pfad, sr, zeitfaktor, id, &abbrechen) {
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
}

/// Dekodieren, umrechnen, dehnen. `None` = abgebrochen.
fn vorbereiten(pfad: &Path, sr: u32, zeitfaktor: f64, id: u64, abbrechen: &AtomicBool) -> Option<Result<Box<VorhoerPuffer>, String>> {
    let roh = match crate::samples::dekodieren(pfad) {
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
    let zf = if zeitfaktor.is_finite() && zeitfaktor > 0.0 { zeitfaktor } else { 1.0 };
    let [l, r] = if (zf - 1.0).abs() > 1e-6 { dehnen([l, r], sr, zf, abbrechen)? } else { [l, r] };
    // Stretch kann Werte außerhalb liefern, nie NaN durchlassen (der Schutz fängt den Rest)
    let sauber = |mut v: Vec<f32>| {
        for x in v.iter_mut() {
            if !x.is_finite() {
                *x = 0.0;
            }
        }
        v
    };
    Some(Ok(Box::new(VorhoerPuffer { id, l: sauber(l), r: sauber(r), pos: 0 })))
}

#[cfg(feature = "stretch")]
fn dehnen(e: [Vec<f32>; 2], sr: u32, zf: f64, abbrechen: &AtomicBool) -> Option<[Vec<f32>; 2]> {
    let analyse = [
        e[0][..e[0].len().min(sr as usize * 30)].to_vec(),
        e[1][..e[1].len().min(sr as usize * 30)].to_vec(),
    ];
    let modus = osynth_stretch::modus_vorschlag(&analyse, sr);
    osynth_stretch::rendern(&e, sr, modus, zf, 0.0, &|| abbrechen.load(Ordering::Relaxed))
}

/// Ohne Stretch-Bibliotheken (Diagnose-Builds): Originaltempo.
#[cfg(not(feature = "stretch"))]
fn dehnen(e: [Vec<f32>; 2], _sr: u32, _zf: f64, _abbrechen: &AtomicBool) -> Option<[Vec<f32>; 2]> {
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
        if let Some(alt) = self.laeuft.take()
            && let Some(aelter) = self.aus.replace(alt)
        {
            anzeige.vorhoer_fertig.store(aelter.id, Ordering::Release);
            muell(VonKern::Muell(Muell::Vorhoeren(aelter)));
        }
        self.laeuft = neu;
    }

    pub fn pegel_setzen(&mut self, faktor: f32) {
        self.pegel_ziel = if faktor.is_finite() { faktor.clamp(0.0, 2.0) } else { 0.0 };
    }

    /// Auf den Ausgang addieren (vor dem Ausgangsschutz).
    pub fn mischen(&mut self, n: usize, aus_l: &mut [f32], aus_r: &mut [f32], anzeige: &Anzeige, muell: &mut impl FnMut(VonKern)) {
        if self.laeuft.is_none() && self.aus.is_none() {
            self.pegel = self.pegel_ziel;
            return;
        }
        let d = 1.0 / n.max(1) as f32;
        let (p0, p1) = (self.pegel, self.pegel_ziel);
        if let Some(v) = self.laeuft.as_mut() {
            let k = n.min(v.l.len().saturating_sub(v.pos));
            for i in 0..k {
                let g = p0 + (p1 - p0) * (i + 1) as f32 * d;
                aus_l[i] += v.l[v.pos + i] * g;
                aus_r[i] += v.r[v.pos + i] * g;
            }
            v.pos += k;
            if v.pos >= v.l.len() {
                let v = self.laeuft.take().expect("eben gesehen");
                anzeige.vorhoer_fertig.store(v.id, Ordering::Release);
                muell(VonKern::Muell(Muell::Vorhoeren(v)));
            }
        }
        if let Some(v) = self.aus.take() {
            let k = n.min(v.l.len().saturating_sub(v.pos));
            for i in 0..k {
                let g = p0 * (1.0 - (i + 1) as f32 * d);
                aus_l[i] += v.l[v.pos + i] * g;
                aus_r[i] += v.r[v.pos + i] * g;
            }
            if self.laeuft.is_none() {
                anzeige.vorhoer_fertig.store(v.id, Ordering::Release);
            }
            muell(VonKern::Muell(Muell::Vorhoeren(v)));
        }
        self.pegel = p1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn puffer(id: u64, n: usize, wert: f32) -> Box<VorhoerPuffer> {
        Box::new(VorhoerPuffer { id, l: vec![wert; n], r: vec![wert; n], pos: 0 })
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
        k.mischen(64, &mut l, &mut r, &a, &mut m);
        assert!(l[63] > 0.49 && l[63] <= 0.5, "{}", l[63]);
        // ersetzen: alter blendet über den nächsten Block aus, neuer spielt
        k.setzen(Some(puffer(2, 1000, 0.25)), &a, &mut m);
        let (mut l, mut r) = ([0f32; 36], [0f32; 36]);
        k.mischen(36, &mut l, &mut r, &a, &mut m);
        assert!((l[35] - 0.25).abs() < 1e-6, "Ende des Blocks nur noch der neue: {}", l[35]);
        assert!(l[0] > 0.7, "Anfang noch mit dem alten: {}", l[0]);
        assert_eq!(a.vorhoer_fertig.load(Ordering::Relaxed), 0, "der neue läuft noch");
        // bis zum Ende: fertig gemeldet
        for _ in 0..40 {
            let (mut l, mut r) = ([0f32; 32], [0f32; 32]);
            k.mischen(32, &mut l, &mut r, &a, &mut m);
        }
        assert_eq!(a.vorhoer_fertig.load(Ordering::Relaxed), 2);
        drop(m);
        assert_eq!(muell.len(), 2, "beide Puffer als Müll zurück");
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
        k.mischen(64, &mut l, &mut r, &a, &mut m);
        k.setzen(None, &a, &mut m);
        let (mut l, mut r) = ([0f32; 64], [0f32; 64]);
        k.mischen(64, &mut l, &mut r, &a, &mut m);
        assert_eq!(l[63], 0.0);
        assert_eq!(a.vorhoer_fertig.load(Ordering::Relaxed), 7);
        let (mut l, mut r) = ([0f32; 64], [0f32; 64]);
        k.mischen(64, &mut l, &mut r, &a, &mut m);
        assert!(l.iter().all(|x| *x == 0.0));
    }
}
