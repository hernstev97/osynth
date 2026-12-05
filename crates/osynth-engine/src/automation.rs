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
use osynth_modell::automation::{sprung_in, wert_bei};
use osynth_modell::{Automation, AutomationsZiel, Kanal, Projekt, Punkt, Skala, db_zu_faktor};
use std::collections::HashMap;

/// Länge eines Stücks beim Mischen mit Automation, Samples (0,33 ms bei 48 kHz)
pub(crate) const SCHRITT: usize = 16;
/// Raster der Parameter-Ereignisse, Samples (1,3 ms bei 48 kHz)
pub(crate) const PARAM_SCHRITT: usize = 64;
/// Höchstens so viele Parameter-Ereignisse je Gerät und Block aus der Automation (der Rest der
/// 256 Plätze bleibt für Noten und Regler). Bei mehr wird das Raster für diesen Block gröber.
const PARAM_BUDGET: usize = 96;
/// Kleinere Änderungen eines Parameters werden nicht gesendet
const PARAM_SCHWELLE: f64 = 1e-7;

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
}

/// Automation eines Kanals für den Audio-Thread.
pub(crate) struct AutoKanal {
    pub kurven: Vec<RtKurve>,
    laut: Option<usize>,
    pan: Option<usize>,
    stumm: Option<usize>,
    /// je Send des Kanals (wie `RtKanal::sends`) die Kurve
    sends: Box<[Option<usize>]>,
    /// Lautstärke, Pan, Stumm oder ein Send ist automatisiert: in Stücken mischen
    pub mischt: bool,
    /// Mindestens eine Plugin-/Geräte-Parameterkurve aktiv (O(1)-Abbruch in `parameter`)
    hat_param: bool,
}

impl AutoKanal {
    #[inline]
    fn wert(&self, k: Option<usize>, schlag: f64) -> Option<f64> {
        wert_bei(&self.kurven[k?].punkte, schlag)
    }

    /// Prüft in O(log P), ob alle Mischkurven (`laut`, `pan`, `stumm`, `sends`) auf dem
    /// gesamten geschlossenen Intervall `[b_min, b_max]` streng konstant sind.
    #[inline]
    fn mischkurven_konstant(&self, b_min: f64, b_max: f64) -> bool {
        fn kurve_konstant(punkte: &[Punkt], b_min: f64, b_max: f64) -> bool {
            if punkte.len() <= 1 {
                return true;
            }
            if b_max < punkte[0].schlag || b_min >= punkte[punkte.len() - 1].schlag {
                return true;
            }
            // Erster Punkt mit `schlag > b_min`: liegt er `<= b_max`, gibt es einen Knick/Sprung im Block
            let i = punkte.partition_point(|p| p.schlag <= b_min);
            if i == 0 || i >= punkte.len() {
                return true;
            }
            if punkte[i].schlag <= b_max {
                return false;
            }
            // Das Intervall liegt strikt zwischen `punkte[i - 1]` und `punkte[i]`: konstant bei gleichem Wert
            punkte[i - 1].wert == punkte[i].wert
        }
        if let Some(k) = self.laut
            && !kurve_konstant(&self.kurven[k].punkte, b_min, b_max)
        {
            return false;
        }
        if let Some(k) = self.pan
            && !kurve_konstant(&self.kurven[k].punkte, b_min, b_max)
        {
            return false;
        }
        if let Some(k) = self.stumm
            && !kurve_konstant(&self.kurven[k].punkte, b_min, b_max)
        {
            return false;
        }
        for &opt in self.sends.iter() {
            if let Some(k) = opt
                && !kurve_konstant(&self.kurven[k].punkte, b_min, b_max)
            {
                return false;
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
        let gehoert = |z: &RtZiel| matches!(z, RtZiel::Parameter { geraet: g, .. } if *g == geraet);
        let anzahl = self.kurven.iter().filter(|k| gehoert(&k.ziel)).count();
        if anzahl == 0 {
            return;
        }
        let mut schritt = PARAM_SCHRITT;
        while (n / schritt + 2) * anzahl > PARAM_BUDGET && schritt < MAX_BLOCK {
            schritt *= 2;
        }
        let uhr = spur.block_uhr - verz as i64;
        for k in self.kurven.iter_mut() {
            let RtZiel::Parameter { geraet: g, param_id } = k.ziel else { continue };
            if g != geraet {
                continue;
            }
            let mut melden = |letzter: &mut f64, off: usize, wert: f64| {
                if !((wert - *letzter).abs() <= PARAM_SCHWELLE) {
                    let e = Ev { offset: off as u32, kind: osynth_ipc::EV_PARAM, flags: osynth_ipc::EV_FLAG_AUTOMATION, param_id, value: wert, ..Default::default() };
                    if schieben(ev, e) {
                        *letzter = wert;
                    }
                }
            };
            let mut j0 = 0usize;
            let mut p0 = spur.bei(uhr);
            let mut s0 = zeit.schlag(p0);
            if let Some(w) = wert_bei(&k.punkte, s0) {
                melden(&mut k.letzter, 0, w);
            }
            loop {
                let j1 = (j0 + schritt).min(n);
                // letztes Sample, das dieses Teilstück prüft: der nächste Rasterpunkt, am
                // Blockende das letzte Sample des Blocks
                let je = if j1 < n { j1 } else { n - 1 };
                if je > j0 {
                    let pe = spur.bei(uhr + je as i64);
                    let se = zeit.schlag(pe);
                    // nur ohne Sprung der Zeitachse (Cycle, Start) liegt ein Kurvensprung auf einem Sample dazwischen
                    if pe - p0 == (je - j0) as i64
                        && let Some((s, danach)) = sprung_in(&k.punkte, s0, se)
                    {
                        let off = j0 + (zeit.sample(s) - p0).clamp(0, (je - j0) as i64) as usize;
                        melden(&mut k.letzter, off, danach);
                    }
                    if j1 < n
                        && let Some(w) = wert_bei(&k.punkte, se)
                    {
                        melden(&mut k.letzter, j1, w);
                    }
                    p0 = pe;
                    s0 = se;
                }
                if j1 >= n {
                    break;
                }
                j0 = j1;
            }
        }
    }

    /// Der Block ging nicht an das Plugin (fehlt, umgangen, zu spät): Werte beim nächsten Mal
    /// erneut senden.
    pub fn parameter_verworfen(&mut self, geraet: usize) {
        for k in self.kurven.iter_mut() {
            if matches!(k.ziel, RtZiel::Parameter { geraet: g, .. } if g == geraet) {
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
/// von [`SCHRITT`] Samples, sonst in einem Stück (bitgleich wie ohne Automation).
pub(crate) fn kanal_mischen(g: &mut Graph, i: usize, n: usize, spur: &Zeitspur, zeit: &Zeitachse) {
    let k = &g.kanaele[i];
    let Some(auto) = k.auto.as_deref() else {
        crate::kern::mischen(g, i, 0, n, None);
        return;
    };
    if !auto.mischt {
        crate::kern::mischen(g, i, 0, n, None);
        return;
    }
    let uhr = spur.block_uhr - k.auto_verz as i64;
    // Schnellpfad für konstante Automationsabschnitte: wenn der Block keinen Zeitsprung enthält,
    // alle Mischkurven im Intervall konstant sind und keine Rampe aktiv ist, genügt ein Stück.
    if n > SCHRITT && !k.defekt && !g.ohne_rampe {
        let p0 = spur.bei(uhr);
        let p1 = spur.bei(uhr + n as i64 - 1);
        let stetig = p1 == p0 || p1 - p0 == (n - 1) as i64;
        if stetig {
            let b0 = zeit.schlag(p0);
            let b1 = zeit.schlag(p1);
            let (b_min, b_max) = if b0 <= b1 { (b0, b1) } else { (b1, b0) };
            if auto.mischkurven_konstant(b_min, b_max) {
                let st = &k.steuer;
                let fader = auto.fader(b1).unwrap_or_else(|| st.faktor.lesen());
                let pan = auto.pan(b1).unwrap_or_else(|| st.pan.lesen());
                let auto_stumm = auto.stumm(b1);
                let (pl, pr) = crate::zeit::pan_faktoren(pan, st.mono.load(std::sync::atomic::Ordering::Relaxed));
                let stumm = st.stumm_haupt.load(std::sync::atomic::Ordering::Relaxed) || auto_stumm;
                let ziel = if stumm { [0.0, 0.0] } else { [fader * pl, fader * pr] };
                let sends_konstant = k.sends.iter().enumerate().all(|(si, s)| {
                    let sz = if s.steuer.stumm.load(std::sync::atomic::Ordering::Relaxed) || auto_stumm {
                        0.0
                    } else {
                        auto.send(si, b1).unwrap_or_else(|| s.steuer.faktor.lesen()) * if s.vor_fader { 1.0 } else { fader }
                    };
                    s.glatt == sz
                });
                if k.glatt == ziel && sends_konstant {
                    crate::kern::mischen(g, i, 0, n, Some(b1));
                    return;
                }
            }
        }
    }
    let mut a = 0;
    while a < n {
        let b = (a + SCHRITT).min(n);
        // Wert am letzten Sample des Stücks: dort endet die Rampe
        let schlag = zeit.schlag(spur.bei(uhr + b as i64 - 1));
        crate::kern::mischen(g, i, a, b, Some(schlag));
        a = b;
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

    fn wirkt(&self, id: &str, k: &Kanal, ziel: &AutomationsZiel) -> bool {
        k.automation.modus.liest()
            && k.automation.kurve(ziel).is_some_and(|c| !c.punkte.is_empty())
            && !self.gehalten.iter().any(|(kid, z)| kid == id && z == ziel)
    }

    /// Stumm-Taste des Kanals, wie sie für Solo-Regeln und Sends zählt: Mit wirksamer
    /// Stumm-Kurve bestimmt die Kurve (im Audio-Thread), die Taste zählt dann nicht.
    pub fn stumm_fest(&self, id: &str, k: &Kanal) -> bool {
        k.stumm && !self.wirkt(id, k, &AutomationsZiel::Stumm)
    }

    fn uebersetzen(&self, id: &str, k: &Kanal, layout: &Layout) -> Option<Box<AutoKanal>> {
        let ki = *layout.index.get(id)?;
        let send_ids = layout.sends.get(ki)?;
        let mut a = AutoKanal {
            kurven: Vec::new(),
            laut: None,
            pan: None,
            stumm: None,
            sends: vec![None; send_ids.len()].into_boxed_slice(),
            mischt: false,
            hat_param: false,
        };
        for c in &k.automation.kurven {
            if !self.wirkt(id, k, &c.ziel) {
                continue;
            }
            let n = a.kurven.len();
            let ziel = match &c.ziel {
                AutomationsZiel::Lautstaerke => {
                    a.laut = Some(n);
                    RtZiel::Lautstaerke
                }
                AutomationsZiel::Pan => {
                    a.pan = Some(n);
                    RtZiel::Pan
                }
                AutomationsZiel::Stumm => {
                    a.stumm = Some(n);
                    RtZiel::Stumm
                }
                AutomationsZiel::Send { send } => {
                    // Sends ohne Weg im Graphen (Ziel fehlt, Schleife) haben nichts zu steuern
                    let Some(si) = send_ids.iter().position(|s| s == send) else { continue };
                    a.sends[si] = Some(n);
                    RtZiel::Send(si)
                }
                AutomationsZiel::Parameter { plugin, param } => {
                    let Some(&(kanal, geraet)) = layout.plugin_ort.get(plugin) else { continue };
                    if kanal != ki {
                        continue;
                    }
                    RtZiel::Parameter { geraet, param_id: *param }
                }
            };
            if matches!(ziel, RtZiel::Parameter { .. }) {
                a.hat_param = true;
            } else {
                a.mischt = true;
            }
            let mut punkte: Vec<Punkt> = c.punkte.iter().copied().filter(|p| p.schlag.is_finite() && p.wert.is_finite()).collect();
            punkte.sort_by(|x, y| x.schlag.total_cmp(&y.schlag));
            a.kurven.push(RtKurve { ziel, punkte: punkte.into_boxed_slice(), letzter: f64::NAN });
        }
        (!a.kurven.is_empty()).then(|| Box::new(a))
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
        RtKurve { ziel, punkte: punkte.iter().map(|&(s, w)| Punkt::neu(s, w)).collect(), letzter: f64::NAN }
    }

    #[test]
    fn parameter_ereignisse_zeitgenau() {
        let zeit = Zeitachse::neu(48000.0, 120.0);
        let mut spur = Zeitspur::neu();
        // Sprung 0,2 → 0,8 bei Schlag 1,01 = Sample 24240, danach Rampe bis Schlag 2 auf 0,0
        let k = kurve(RtZiel::Parameter { geraet: 1, param_id: 7 }, &[(0.0, 0.2), (1.01, 0.2), (1.01, 0.8), (2.0, 0.0)]);
        let mut a = AutoKanal { kurven: vec![k], laut: None, pan: None, stumm: None, sends: Box::new([]), mischt: false, hat_param: true };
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
        let mut a = AutoKanal { kurven, laut: None, pan: None, stumm: None, sends: Box::new([]), mischt: false, hat_param: true };
        let mut ev: Vec<Ev> = Vec::with_capacity(256);
        spur.block(4096, &[(0, 0, 4096)], 0);
        a.parameter(0, 0, 4096, &spur, &zeit, &mut ev);
        assert!(ev.len() <= PARAM_BUDGET + 8, "{}", ev.len());
        assert!(ev.len() >= 8 * 8, "jeder Parameter mehrmals je Block: {}", ev.len());
    }
}
