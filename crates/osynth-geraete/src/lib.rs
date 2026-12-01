//! # osynth-geraete – die eigenen Geräte von OSYNTH
//!
//! Kanal-EQ (OSY-29) und Kompressor (OSY-58) samt ihren DSP-Bausteinen ([`bausteine`]). Die
//! Einstellungen sind reine Daten im Projektmodell (`osynth_modell::geraete`); dieses Crate
//! rechnet den Klang. Kein I/O, keine Oberfläche.
//!
//! ## Vertrag mit der Engine
//!
//! Je Geräte-Instanz (`Plugin::id`) gibt es:
//!
//! * [`Geteilt`] (in einem `Arc`, lebt so lange wie die Instanz im Projekt, überlebt jeden
//!   Neuaufbau des Graphen): Soll-Werte aller Parameter als Atomics, der Umgehen-Schalter und
//!   die [`Anzeige`] (Pegel, Pegelminderung, Dynamik je Band, Abgriffe für den Analyzer). Die
//!   Steuerung ruft bei jeder Änderung des Projekts [`Geteilt::abgleichen`] auf; die Oberfläche
//!   liest die Anzeige.
//! * [`Instanz`] (gehört dem Audio-Graphen): das rechnende Gerät. [`Instanz::neu`] reserviert
//!   alles (außerhalb des Audio-Threads), [`Instanz::prozess`] rechnet einen Block an Ort und
//!   Stelle, **ohne Speicherreservierung, Sperre oder I/O**. Beim Tausch des Graphen wandert
//!   die Instanz in den neuen Graphen, damit Filterzustände und Hüllkurven nicht abreißen.
//!
//! Parameter kommen auf zwei Wegen an: aus dem Modell über [`Geteilt`] (natürliche Werte) und
//! zeitgenau aus der Automation über [`Instanz::parameter_normiert`] (0…1 wie bei fremden
//! Plugins). Jedes Gerät glättet selbst, sodass kein Sprung knackt.
//!
//! ## Echtzeit
//! Denormal-Schutz setzt der Aufrufer je Block ([`bausteine::denormal::Schutz`]).
//!
//! ## Neues Gerät anlegen
//! `EigenArt` und die Einstellungen in `osynth_modell::geraete` ergänzen, hier ein Modul mit
//! einem Typ, der [`Geraet`] erfüllt, und es in [`geraet_bauen`] eintragen.
use osynth_modell::{EQ_BAENDER, EigenArt, EigenGeraet, param_bereich};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

pub mod bausteine;
pub mod eq;
pub mod kompressor;
pub mod messung;
pub mod werkzeug;

pub use bausteine::abgriff::Abgriff;

/// f32 als Atomic.
#[derive(Debug, Default)]
pub struct AtomF32(AtomicU32);

impl AtomF32 {
    pub fn neu(v: f32) -> Self {
        AtomF32(AtomicU32::new(v.to_bits()))
    }
    #[inline]
    pub fn lesen(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
    #[inline]
    pub fn setzen(&self, v: f32) {
        self.0.store(v.to_bits(), Ordering::Relaxed)
    }
    /// Wert holen und durch `v` ersetzen (Spitzenwerte: lesen und zurücksetzen).
    #[inline]
    pub fn tauschen(&self, v: f32) -> f32 {
        f32::from_bits(self.0.swap(v.to_bits(), Ordering::Relaxed))
    }
    /// Audio-Thread: auf `v` anheben, wenn `v` größer ist.
    #[inline]
    pub fn anheben(&self, v: f32) {
        if v > self.lesen() {
            self.setzen(v);
        }
    }
}

/// Welcher Abgriff des Analyzers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbgriffOrt {
    /// Eingang des Geräts
    Vor = 0,
    /// Ausgang des Geräts
    Nach = 1,
    /// externe Sidechain
    Sidechain = 2,
}

/// Was das Gerät der Oberfläche zeigt. Der Audio-Thread schreibt, die Oberfläche liest.
pub struct Anzeige {
    /// Abtastrate, mit der das Gerät gerade rechnet (0 = rechnet noch nicht)
    pub abtastrate: AtomicU32,
    /// Zählt die gerechneten Blöcke (steht er still, läuft das Gerät nicht)
    pub bloecke: AtomicU64,
    /// Spitze am Eingang links/rechts seit dem letzten Lesen (linear; mit `tauschen(0.0)` holen)
    pub ein_spitze: [AtomF32; 2],
    /// Spitze am Ausgang links/rechts seit dem letzten Lesen
    pub aus_spitze: [AtomF32; 2],
    /// Kompressor: Pegelminderung im Augenblick, dB ≥ 0
    pub minderung_db: AtomF32,
    /// Kompressor: größte Pegelminderung seit dem letzten Lesen, dB ≥ 0 (`tauschen(0.0)`)
    pub minderung_max_db: AtomF32,
    /// Kompressor: Pegel am Detektor im Augenblick, dBFS (Punkt auf der Kennlinie)
    pub detektor_db: AtomF32,
    /// Kompressor: Der Limiter hat seit dem letzten Lesen begrenzt (`swap(false)`)
    pub limiter_aktiv: AtomicBool,
    /// EQ: Versatz des Gains je Band durch die Dynamik im Augenblick, dB (0 = statisch)
    pub band_dyn_db: [AtomF32; EQ_BAENDER],
    /// Kanal-Werkzeug: Phasenkorrelation im Augenblick (−1 = gegenphasig, 0 = unkorreliert, +1 = mono)
    pub korrelation: AtomF32,
    /// Die Oberfläche zeigt das Gerät groß: Analyzer-Abgriffe füllen. Sonst spart der
    /// Audio-Thread das Schreiben.
    pub analyzer_an: AtomicBool,
    /// An der Sidechain liegt in diesem Block eine externe Quelle an
    pub sidechain_da: AtomicBool,
    abgriffe: [Abgriff; 3],
}

impl Anzeige {
    fn neu() -> Anzeige {
        Anzeige {
            abtastrate: AtomicU32::new(0),
            bloecke: AtomicU64::new(0),
            ein_spitze: Default::default(),
            aus_spitze: Default::default(),
            minderung_db: AtomF32::neu(0.0),
            minderung_max_db: AtomF32::neu(0.0),
            detektor_db: AtomF32::neu(-200.0),
            limiter_aktiv: AtomicBool::new(false),
            band_dyn_db: std::array::from_fn(|_| AtomF32::neu(0.0)),
            korrelation: AtomF32::neu(0.0),
            analyzer_an: AtomicBool::new(false),
            sidechain_da: AtomicBool::new(false),
            abgriffe: [Abgriff::neu(), Abgriff::neu(), Abgriff::neu()],
        }
    }

    pub fn abgriff(&self, ort: AbgriffOrt) -> &Abgriff {
        &self.abgriffe[ort as usize]
    }
}

/// Zustand einer Geräte-Instanz, den Steuerung, Audio-Thread und Oberfläche teilen.
pub struct Geteilt {
    pub art: EigenArt,
    /// Soll-Wert je Parameter-ID (natürlicher Wert als f64-Bits); `NAN` = ID nicht belegt
    soll: Box<[AtomicU64]>,
    /// wächst bei jeder Änderung von `soll`
    version: AtomicU64,
    /// Gerät umgangen (`Plugin::umgangen`); die Instanz blendet knackfrei über
    pub umgangen: AtomicBool,
    pub anzeige: Anzeige,
}

impl Geteilt {
    pub fn neu(g: &EigenGeraet) -> Arc<Geteilt> {
        let art = g.art();
        let geteilt = Geteilt {
            art,
            soll: (0..art.param_anzahl()).map(|_| AtomicU64::new(f64::NAN.to_bits())).collect(),
            version: AtomicU64::new(0),
            umgangen: AtomicBool::new(false),
            anzeige: Anzeige::neu(),
        };
        geteilt.abgleichen(g);
        Arc::new(geteilt)
    }

    /// Steuerung: Einstellungen aus dem Modell übernehmen. Billig, wenn sich nichts geändert hat.
    /// `g` muss dieselbe Art haben wie beim Anlegen (sonst geschieht nichts).
    pub fn abgleichen(&self, g: &EigenGeraet) {
        if g.art() != self.art {
            return;
        }
        let mut geaendert = false;
        for (id, platz) in self.soll.iter().enumerate() {
            let Some(w) = g.wert(id as u32) else { continue };
            if platz.swap(w.to_bits(), Ordering::Relaxed) != w.to_bits() {
                geaendert = true;
            }
        }
        if geaendert {
            self.version.fetch_add(1, Ordering::Release);
        }
    }

    /// Soll-Wert eines Parameters (natürlicher Wert), `None` = ID nicht belegt.
    pub fn soll(&self, id: u32) -> Option<f64> {
        let w = f64::from_bits(self.soll.get(id as usize)?.load(Ordering::Relaxed));
        (!w.is_nan()).then_some(w)
    }

    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Acquire)
    }
}

/// Ein rechnendes Gerät. Alle Methoden laufen im Audio-Thread: keine Speicherreservierung,
/// keine Sperre, kein I/O. Reserviert wird nur beim Anlegen.
pub trait Geraet: Send {
    /// Ziel eines Parameters setzen (natürlicher Wert, schon auf den Bereich begrenzt). Das
    /// Gerät gleitet selbst knackfrei dorthin.
    fn parameter(&mut self, id: u32, wert: f64);

    /// Alle Gleitwerte sofort auf ihr Ziel setzen (nach dem Anlegen, vor dem ersten Block).
    fn einrasten(&mut self);

    /// Einen Block an Ort und Stelle rechnen. `l.len() == r.len()`, höchstens `max_block` aus
    /// dem Anlegen. `sidechain`: Summe der externen Quellen, gleich lang, zeitgleich zum
    /// Eingang; `None` = keine Quelle gewählt (dynamische Bänder und der Detektor hören dann
    /// auf das eigene Signal).
    fn prozess(&mut self, l: &mut [f32], r: &mut [f32], sidechain: Option<[&[f32]; 2]>, anzeige: &Anzeige);

    /// Zustand löschen (Filter, Hüllkurven), Einstellungen bleiben.
    fn zuruecksetzen(&mut self);

    /// Latenz in Samples, fest für die Lebensdauer des Geräts (siehe [`latenz`]).
    fn latenz(&self) -> usize {
        0
    }
}

/// Gerät der passenden Art anlegen (Werkseinstellungen; die Werte setzt [`Instanz::neu`]).
pub fn geraet_bauen(art: EigenArt, abtastrate: f64, max_block: usize) -> Box<dyn Geraet> {
    match art {
        EigenArt::KanalEq => Box::new(eq::KanalEq::neu(abtastrate, max_block)),
        EigenArt::Kompressor => Box::new(kompressor::Kompressor::neu(abtastrate, max_block)),
        EigenArt::Werkzeug => Box::new(werkzeug::KanalWerkzeug::neu(abtastrate, max_block)),
    }
}

/// Latenz in Samples, die ein Gerät mit diesen Einstellungen bei dieser Abtastrate meldet. Die
/// Engine baut den Graphen neu, wenn sich der Wert ändert (Latenzausgleich). Heute immer 0:
/// EQ und Kompressor rechnen ohne Vorausschau und minimalphasig.
pub fn latenz(g: &EigenGeraet, abtastrate: f64) -> usize {
    let _ = (g, abtastrate);
    0
}

/// Dauer der Überblendung beim Umgehen in Sekunden
const UMGEHEN_BLENDE_S: f64 = 0.010;

/// Eine Geräte-Instanz im Audio-Graphen: Gerät, Parameter-Abgleich, Umgehen, Anzeige.
pub struct Instanz {
    geraet: Box<dyn Geraet>,
    geteilt: Arc<Geteilt>,
    /// Version von `Geteilt::soll`, die das Gerät schon kennt
    gesehen: u64,
    /// zuletzt übernommener Soll-Wert je ID (damit die Automation nicht überschrieben wird,
    /// solange sich im Modell nichts ändert)
    werte: Box<[f64]>,
    /// 0 = Gerät an, 1 = umgangen; gleitet
    umgehen: f32,
    umgehen_schritt: f32,
    trocken: [Box<[f32]>; 2],
    abtastrate: f64,
}

impl Instanz {
    /// Anlegen und alle Werte aus `geteilt` übernehmen. Außerhalb des Audio-Threads aufrufen.
    pub fn neu(geteilt: Arc<Geteilt>, abtastrate: f64, max_block: usize) -> Instanz {
        let mut geraet = geraet_bauen(geteilt.art, abtastrate, max_block);
        let gesehen = geteilt.version();
        let werte: Box<[f64]> = (0..geteilt.art.param_anzahl()).map(|id| geteilt.soll(id).unwrap_or(f64::NAN)).collect();
        for (id, w) in werte.iter().enumerate() {
            if !w.is_nan() {
                geraet.parameter(id as u32, *w);
            }
        }
        geraet.einrasten();
        let umgangen = geteilt.umgangen.load(Ordering::Relaxed);
        Instanz {
            geraet,
            geteilt,
            gesehen,
            werte,
            umgehen: if umgangen { 1.0 } else { 0.0 },
            umgehen_schritt: (1.0 / (UMGEHEN_BLENDE_S * abtastrate)) as f32,
            trocken: [vec![0.0; max_block].into_boxed_slice(), vec![0.0; max_block].into_boxed_slice()],
            abtastrate,
        }
    }

    pub fn geteilt(&self) -> &Arc<Geteilt> {
        &self.geteilt
    }

    pub fn abtastrate(&self) -> f64 {
        self.abtastrate
    }

    pub fn latenz(&self) -> usize {
        self.geraet.latenz()
    }

    /// Audio-Thread: Parameter aus der Automation setzen, normiert 0…1. Gilt, bis die
    /// Automation oder das Modell ihn wieder ändert.
    #[inline]
    pub fn parameter_normiert(&mut self, id: u32, normiert: f64) {
        if let Some(b) = param_bereich(self.geteilt.art, id) {
            self.geraet.parameter(id, b.wert(normiert));
        }
    }

    /// Audio-Thread: Zustand löschen (z. B. nach einem Sprung im Transport).
    pub fn zuruecksetzen(&mut self) {
        self.geraet.zuruecksetzen();
    }

    /// Audio-Thread: einen Block an Ort und Stelle rechnen (höchstens `max_block` Samples).
    pub fn prozess(&mut self, l: &mut [f32], r: &mut [f32], sidechain: Option<[&[f32]; 2]>) {
        let n = l.len().min(r.len()).min(self.trocken[0].len());
        let (l, r) = (&mut l[..n], &mut r[..n]);
        let sidechain = sidechain.map(|[a, b]| [&a[..n.min(a.len())], &b[..n.min(b.len())]]).filter(|[a, b]| a.len() == n && b.len() == n);
        let geteilt = &*self.geteilt;
        let az = &geteilt.anzeige;
        // Parameter aus dem Modell: nur was sich dort geändert hat
        let version = geteilt.version();
        if version != self.gesehen {
            self.gesehen = version;
            for (id, alt) in self.werte.iter_mut().enumerate() {
                let Some(w) = geteilt.soll(id as u32) else { continue };
                if w.to_bits() != alt.to_bits() {
                    *alt = w;
                    self.geraet.parameter(id as u32, w);
                }
            }
        }
        az.abtastrate.store(self.abtastrate as u32, Ordering::Relaxed);
        az.bloecke.fetch_add(1, Ordering::Relaxed);
        az.sidechain_da.store(sidechain.is_some(), Ordering::Relaxed);
        az.ein_spitze[0].anheben(spitze(l));
        az.ein_spitze[1].anheben(spitze(r));
        let analyzer = az.analyzer_an.load(Ordering::Relaxed);
        if analyzer {
            az.abgriff(AbgriffOrt::Vor).schreiben(l, r);
            if let Some([a, b]) = sidechain {
                az.abgriff(AbgriffOrt::Sidechain).schreiben(a, b);
            }
        }
        let umgangen = geteilt.umgangen.load(Ordering::Relaxed);
        let ziel = if umgangen { 1.0 } else { 0.0 };
        if self.umgehen == 1.0 && ziel == 1.0 {
            // ganz umgangen: das Gerät ruht (Latenz ist 0, also kein Umweg nötig)
        } else if self.umgehen == ziel {
            self.geraet.prozess(l, r, sidechain, az);
        } else {
            // Übergang: trocken und bearbeitet überblenden
            self.trocken[0][..n].copy_from_slice(l);
            self.trocken[1][..n].copy_from_slice(r);
            self.geraet.prozess(l, r, sidechain, az);
            let schritt = if ziel > self.umgehen { self.umgehen_schritt } else { -self.umgehen_schritt };
            let mut u = self.umgehen;
            for i in 0..n {
                u = (u + schritt).clamp(0.0, 1.0);
                l[i] += (self.trocken[0][i] - l[i]) * u;
                r[i] += (self.trocken[1][i] - r[i]) * u;
            }
            self.umgehen = u;
            if u == 1.0 {
                self.geraet.zuruecksetzen();
            }
        }
        az.aus_spitze[0].anheben(spitze(l));
        az.aus_spitze[1].anheben(spitze(r));
        if analyzer {
            az.abgriff(AbgriffOrt::Nach).schreiben(l, r);
        }
    }
}

#[inline]
fn spitze(x: &[f32]) -> f32 {
    let mut s = 0.0f32;
    for v in x {
        let a = v.abs();
        if a > s {
            s = a;
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{KompEinstellung, eq_param, komp_param};

    #[test]
    fn abgleich_meldet_nur_aenderungen() {
        let mut g = EigenArt::Kompressor.standard();
        let t = Geteilt::neu(&g);
        let v = t.version();
        t.abgleichen(&g);
        assert_eq!(t.version(), v, "nichts geändert: keine neue Version");
        g.setzen(komp_param::SCHWELLE, -30.0);
        t.abgleichen(&g);
        assert_eq!(t.version(), v + 1);
        assert_eq!(t.soll(komp_param::SCHWELLE), Some(-30.0));
        assert_eq!(t.soll(999), None);
        // andere Art: wird ignoriert
        t.abgleichen(&EigenArt::KanalEq.standard());
        assert_eq!(t.version(), v + 1);
        assert_eq!(KompEinstellung::default().schwelle_db, -20.0);
    }

    #[test]
    fn eq_soll_werte_decken_alle_plaetze() {
        let mut g = EigenArt::KanalEq.standard();
        g.setzen(eq_param::band(23, eq_param::GAIN), 3.0);
        let t = Geteilt::neu(&g);
        assert_eq!(t.soll(eq_param::band(23, eq_param::BENUTZT)), Some(1.0));
        assert_eq!(t.soll(eq_param::band(23, eq_param::GAIN)), Some(3.0));
        assert_eq!(t.soll(eq_param::band(0, eq_param::BENUTZT)), Some(0.0));
    }

    #[test]
    fn umgehen_blendet_ohne_sprung() {
        let mut g = EigenArt::KanalEq.standard();
        g.setzen(eq_param::AUSGANG, -12.0);
        let t = Geteilt::neu(&g);
        let mut inst = Instanz::neu(t.clone(), 48_000.0, 512);
        let block = |inst: &mut Instanz| {
            let mut l = [0.5f32; 256];
            let mut r = [0.5f32; 256];
            inst.prozess(&mut l, &mut r, None);
            l
        };
        for _ in 0..20 {
            block(&mut inst);
        }
        let an = block(&mut inst)[255];
        t.umgangen.store(true, Ordering::Relaxed);
        let mut vor = an;
        for _ in 0..8 {
            for v in block(&mut inst) {
                assert!((v - vor).abs() < 0.01, "Sprung beim Umgehen: {vor} → {v}");
                vor = v;
            }
        }
        assert_eq!(vor, 0.5, "umgangen: Eingang unverändert");
    }
}
