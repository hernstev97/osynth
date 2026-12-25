//! # osynth-geraete – die eigenen Geräte von OSYNTH
//!
//! Kanal-EQ (OSY-29), Kompressor (OSY-58), Kanal-Werkzeug (OSY-30), Limiter (OSY-60),
//! Multiband-Dynamik (OSY-61), Sampler (OSY-99), Clipper (OSY-108), Transient-Shaper (OSY-109)
//! und Dreiband-Kompressor (OSY-110) samt ihren DSP-Bausteinen ([`bausteine`]). Die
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

// OSY-111: OSYNTH Analyse (Modulares Metering- & Visualisierungs-Plugin)
pub mod analyse;
// OSY-110: Dreiband-Kompressor auf- und abwärts
pub mod aufab;
pub mod bausteine;
// OSY-139: OSYNTH Chorus (Klassisch, 3-Phasen-Ensemble, Dimension, Juno-BBD)
pub mod chorus;
// OSY-108: Clipper
pub mod clipper;
// OSY-125: OSYNTH Echo (Flaggschiff-Delay)
pub mod delay;
pub mod eq;
// OSY-139: OSYNTH Flanger (Klassisch, Through-Zero mit PDC, Tape, Jet-BBD)
pub mod flanger;
pub mod kompressor;
// OSY-112: L-Faux (Kurvenformer, Trance-Gate, Filter & Pan)
pub mod lfo;
pub mod limiter;
pub mod messung;
pub mod multiband;
// OSY-139: OSYNTH Phaser (2/4/6/8/12 Stufen & Endlos-Barberpole)
pub mod phaser;
// OSY-124: OSYNTH Raumhall (Flaggschiff-Reverb)
pub mod reverb;
pub mod sampler;
// OSY-109: Transient-Shaper
pub mod transient;
pub mod werkzeug;
// Gemeinsamer Zeit- & Modulations-DSP-Kern (OSY-124 Reverb, OSY-125 Delay, OSY-139 Modulation)
pub mod zeit_kern;

pub use bausteine::abgriff::Abgriff;
pub use lfo::{LfoAnzeige, LfoKurveBruecke, LfoKurveDaten};
pub use sampler::{SamplerAnzeige, SamplerAudio, SamplerBruecke, SamplerDaten};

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

/// Anzahl der Verlaufspunkte für die Limiter-Wellenform- und GR-Kurve (~4,2 s bei 60 Hz).
pub const LIMITER_VERLAUF_N: usize = 256;

/// Lockfreier Ringpuffer für den Limiter-Echtzeitverlauf (Audio-Thread schreibt, Oberfläche liest).
pub struct LimiterVerlauf {
    /// Eingangs-Spitze (nach Gain, linear, 0…4)
    pub ein: Box<[AtomF32]>,
    /// Ausgangs-Spitze (linear, 0…2)
    pub aus: Box<[AtomF32]>,
    /// Pegelminderung in dB (≥ 0)
    pub gr_db: Box<[AtomF32]>,
    /// monoton wachsender Schreibzeiger
    pub zeiger: AtomicU64,
}

impl LimiterVerlauf {
    fn neu() -> Self {
        LimiterVerlauf {
            ein: (0..LIMITER_VERLAUF_N).map(|_| AtomF32::neu(0.0)).collect(),
            aus: (0..LIMITER_VERLAUF_N).map(|_| AtomF32::neu(0.0)).collect(),
            gr_db: (0..LIMITER_VERLAUF_N).map(|_| AtomF32::neu(0.0)).collect(),
            zeiger: AtomicU64::new(0),
        }
    }

    #[inline]
    pub fn schieben(&self, ein: f32, aus: f32, gr_db: f32) {
        let idx = self.zeiger.load(Ordering::Relaxed);
        let slot = (idx as usize) % LIMITER_VERLAUF_N;
        self.ein[slot].setzen(ein);
        self.aus[slot].setzen(aus);
        self.gr_db[slot].setzen(gr_db);
        self.zeiger.store(idx.wrapping_add(1), Ordering::Release);
    }

    /// Kopiert die letzten `LIMITER_VERLAUF_N` Punkte in zeitlicher Reihenfolge (alt → neu).
    pub fn lesen(&self, ziel: &mut [(f32, f32, f32); LIMITER_VERLAUF_N]) {
        let ende = self.zeiger.load(Ordering::Acquire);
        let start = ende.saturating_sub(LIMITER_VERLAUF_N as u64);
        let anzahl = (ende - start) as usize;
        let offset = LIMITER_VERLAUF_N - anzahl;
        for item in &mut ziel[..offset] {
            *item = (0.0, 0.0, 0.0);
        }
        for i in 0..anzahl {
            let slot = ((start + i as u64) as usize) % LIMITER_VERLAUF_N;
            ziel[offset + i] = (self.ein[slot].lesen(), self.aus[slot].lesen(), self.gr_db[slot].lesen());
        }
    }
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
    /// Kompressor / Limiter: Pegelminderung im Augenblick, dB ≥ 0
    pub minderung_db: AtomF32,
    /// Kompressor / Limiter: größte Pegelminderung seit dem letzten Lesen, dB ≥ 0 (`tauschen(0.0)`)
    pub minderung_max_db: AtomF32,
    /// Kompressor: Pegel am Detektor im Augenblick, dBFS (Punkt auf der Kennlinie)
    pub detektor_db: AtomF32,
    /// Kompressor / Limiter: Der Limiter hat seit dem letzten Lesen begrenzt (`swap(false)`)
    pub limiter_aktiv: AtomicBool,
    /// Limiter: True-Peak am Ausgang seit dem letzten Lesen in dBTP (`tauschen(-200.0)`)
    pub limiter_tp_db: AtomF32,
    /// Limiter: Kurzzeit-Lautheit (3 s K-gewichtet) am Ausgang in LUFS
    pub limiter_lufs_kurz: AtomF32,
    /// Limiter: Echtzeit-Wellenform- und GR-Verlauf
    pub limiter_verlauf: LimiterVerlauf,
    /// Limiter: alles, was seine Oberfläche zeigt (Verlauf in hoher Auflösung, Spitzen, wahre
    /// Spitzen, Lautheit). Bei anderen Geräten leer.
    pub limiter: limiter::LimiterAnzeige,
    /// EQ: Versatz des Gains je Band durch die Dynamik im Augenblick, dB (0 = statisch)
    pub band_dyn_db: [AtomF32; EQ_BAENDER],
    /// EQ: Pegel am Auslöser, wirksame Schwelle und Regelung je Frequenz der spektralen Bänder
    /// (gefüllt, solange `analyzer_an`). Bei anderen Geräten leer.
    pub eq: eq::anzeige::EqAnzeige,
    /// Kanal-Werkzeug: Phasenkorrelation im Augenblick (−1 = gegenphasig, 0 = unkorreliert, +1 = mono)
    pub korrelation: AtomF32,
    /// Die Oberfläche zeigt das Gerät groß: Analyzer-Abgriffe füllen. Sonst spart der
    /// Audio-Thread das Schreiben.
    pub analyzer_an: AtomicBool,
    /// An der Sidechain liegt in diesem Block eine externe Quelle an
    pub sidechain_da: AtomicBool,
    /// Multiband-Dynamik: Pegeländerung und Detektorpegel je Band
    pub multiband: multiband::MbAnzeige,
    /// Sampler: aktive Stimmen, Abspielköpfe, LFOs, Recorder-Pegel (OSY-99)
    pub sampler: SamplerAnzeige,
    /// Clipper: Verlauf der abgeschnittenen Spitzen, wahre Spitze am Ausgang (OSY-108)
    pub clipper: clipper::ClipAnzeige,
    /// Transient-Shaper: Verlauf der Pegeländerung (OSY-109)
    pub transient: transient::TransientAnzeige,
    /// Dreiband-Kompressor: Pegel und Pegeländerung je Band (OSY-110)
    pub aufab: aufab::AufAbAnzeige,
    /// L-Faux: Playhead-Phase, geglätteter Kurvenwert und Laufzustand (OSY-112)
    pub lfo: lfo::LfoAnzeige,
    /// Raumhall: Wet-Pegelspitzen, Ducking-Minderung und Aktivität (OSY-124)
    pub reverb: reverb::ReverbAnzeige,
    /// Echo: Wet-Pegelspitzen, effektive Zeiten, Ducking und Aktivität (OSY-125)
    pub delay: delay::DelayAnzeige,
    /// Chorus: Wet-Pegelspitzen, Stimmen-LFOs und Stereo-Korrelation (OSY-139)
    pub chorus: chorus::ChorusAnzeige,
    /// Flanger: Wet-Pegelspitzen, Kamm-/Through-Zero-Position und LFO (OSY-139)
    pub flanger: flanger::FlangerAnzeige,
    /// Phaser: Wet-Pegelspitzen, Kerben-Mittenfrequenz und LFO/Barberpole-Phase (OSY-139)
    pub phaser: phaser::PhaserAnzeige,
    /// Analyse: Stereo-Ringpuffer, BS.1770-4-Lautheit, True Peak, Korrelation, Balance & Verlauf (OSY-111)
    pub analyse: analyse::AnalyseAnzeige,
    abgriffe: [Abgriff; 3],
}

impl Anzeige {
    fn neu(art: EigenArt) -> Anzeige {
        Anzeige {
            abtastrate: AtomicU32::new(0),
            bloecke: AtomicU64::new(0),
            ein_spitze: Default::default(),
            aus_spitze: Default::default(),
            minderung_db: AtomF32::neu(0.0),
            minderung_max_db: AtomF32::neu(0.0),
            detektor_db: AtomF32::neu(-200.0),
            limiter_aktiv: AtomicBool::new(false),
            limiter_tp_db: AtomF32::neu(-200.0),
            limiter_lufs_kurz: AtomF32::neu(-200.0),
            limiter_verlauf: LimiterVerlauf::neu(),
            limiter: limiter::LimiterAnzeige::neu(art == EigenArt::Limiter),
            band_dyn_db: std::array::from_fn(|_| AtomF32::neu(0.0)),
            eq: eq::anzeige::EqAnzeige::neu(art == EigenArt::KanalEq),
            korrelation: AtomF32::neu(0.0),
            analyzer_an: AtomicBool::new(false),
            sidechain_da: AtomicBool::new(false),
            multiband: multiband::MbAnzeige::neu(),
            sampler: SamplerAnzeige::neu(),
            clipper: clipper::ClipAnzeige::neu(),
            transient: transient::TransientAnzeige::neu(),
            aufab: aufab::AufAbAnzeige::neu(),
            lfo: lfo::LfoAnzeige::neu(),
            reverb: reverb::ReverbAnzeige::neu(),
            delay: delay::DelayAnzeige::neu(),
            chorus: chorus::ChorusAnzeige::neu(),
            flanger: flanger::FlangerAnzeige::neu(),
            phaser: phaser::PhaserAnzeige::neu(),
            analyse: analyse::AnalyseAnzeige::neu(art == EigenArt::Analyse),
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
    /// Abhören (Solo) auf Wunsch der Oberfläche: 0 = aus, sonst ein Code des Geräts (Kanal-EQ:
    /// [`eq::abhoeren_code`]). Steht **nicht** im Projekt: Die Oberfläche setzt den Wert,
    /// solange die Maus hält, und danach wieder 0. Die Instanz reicht Änderungen über
    /// [`Geraet::abhoeren`] an das Gerät.
    pub abhoeren: AtomicU32,
    /// Nur beim Sampler: lockfreie Übergabe vorbereiteter Sample-/Slice-Daten an den Audio-Thread
    pub sampler_bruecke: Option<Arc<SamplerBruecke>>,
    /// Nur bei L-Faux: lockfreie Übergabe der Kurvenpunkte an den Audio-Thread (OSY-112)
    pub lfo_bruecke: Option<Arc<LfoKurveBruecke>>,
    pub anzeige: Anzeige,
}

/// Begrenzt einen Parameterwert auf seinen definierten Bereich ([`param_bereich`]).
/// Nicht-endliche Werte fallen auf den Standardwert zurück (oder werden bei unbelegter ID
/// verworfen). Ohne Speicherreservierung.
///
/// Ausnahme für die Bandfrequenz des Kanal-EQ: `bausteine/filter.rs` und `eq/phase.rs`
/// verarbeiten Frequenzen bis `1.0e6` Hz sauber, und der Bitgleichheits-Rückfalltest
/// `eq_umbau::fahrten_ohne_umbau_rechnen_bitgleich_wie_vor_ge17` fährt ein Band über
/// `eq_param::FREQ_MAX` (30 kHz) bis ~40,9 kHz; die Obergrenze liegt dort daher bei `1.0e6` Hz.
#[inline]
fn param_begrenzen(art: EigenArt, id: u32, wert: f64) -> Option<f64> {
    let w = match param_bereich(art, id) {
        Some(b) => {
            if art == EigenArt::KanalEq
                && matches!(osynth_modell::eq_param::zerlegen(id), Some((_, osynth_modell::eq_param::FREQUENZ)))
            {
                if wert.is_finite() { wert.clamp(b.min, 1.0e6) } else { b.standard }
            } else {
                b.begrenzen(wert)
            }
        }
        None => wert,
    };
    w.is_finite().then_some(w)
}

impl Geteilt {
    pub fn neu(g: &EigenGeraet) -> Arc<Geteilt> {
        Self::versuchen_neu(g).expect("Geteilt::neu nur für bekannte eigene Geräte")
    }

    pub fn versuchen_neu(g: &EigenGeraet) -> Option<Arc<Geteilt>> {
        let art = g.art()?;
        let geteilt = Geteilt {
            art,
            soll: (0..art.param_anzahl()).map(|_| AtomicU64::new(f64::NAN.to_bits())).collect(),
            version: AtomicU64::new(0),
            umgangen: AtomicBool::new(false),
            abhoeren: AtomicU32::new(0),
            sampler_bruecke: (art == EigenArt::Sampler).then(|| Arc::new(SamplerBruecke::neu())),
            lfo_bruecke: (art == EigenArt::LfoTool).then(|| Arc::new(LfoKurveBruecke::neu())),
            anzeige: Anzeige::neu(art),
        };
        geteilt.abgleichen(g);
        Some(Arc::new(geteilt))
    }

    /// Steuerung: Einstellungen aus dem Modell übernehmen. Billig, wenn sich nichts geändert hat.
    /// `g` muss dieselbe Art haben wie beim Anlegen (sonst geschieht nichts).
    pub fn abgleichen(&self, g: &EigenGeraet) {
        if g.art() != Some(self.art) {
            return;
        }
        if let EigenGeraet::LfoTool(lfo) = g
            && let Some(b) = &self.lfo_bruecke
        {
            b.abgleichen(&lfo.punkte);
        }
        let mut geaendert = false;
        for (id, platz) in self.soll.iter().enumerate() {
            let Some(roh) = g.wert(id as u32) else { continue };
            let Some(w) = param_begrenzen(self.art, id as u32, roh) else { continue };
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
    /// Der erste Aufruf kommt aus [`Instanz::neu`], außerhalb des Audio-Threads: Ein Gerät darf
    /// dabei noch Speicher reservieren und festlegen, was für seine Lebensdauer feststeht
    /// (der Kanal-EQ seinen Phasenmodus und damit die Latenz).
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

    /// Abhören (Solo) umschalten: `code` aus [`Geteilt::abhoeren`], 0 = aus. Das Gerät blendet
    /// knackfrei um und ändert seine Latenz dabei nicht. Vorgabe: Das Gerät kennt kein Abhören.
    fn abhoeren(&mut self, _code: u32) {}
    /// MIDI-Ereignis (3 rohe MIDI-Bytes), zeitgenau im Block (nur Instrumente).
    fn midi(&mut self, _daten: [u8; 3]) {}

    /// Transport-Kontext vor einem Block (Tempo in BPM, spielt, Position in Schlägen).
    fn transport(&mut self, _bpm: f64, _spielt: bool, _schlag: f64) {}

    /// Alle laufenden Noten weich abbrechen (z. B. Stopp / All Notes Off).
    fn alle_noten_aus(&mut self) {}

    /// Abgelöste Heap-Objekte für die Freigabe außerhalb des Audio-Threads (`VonKern::Muell`).
    fn muell_abholen(&mut self) -> Option<Box<dyn std::any::Any + Send>> {
        None
    }
}

/// Gerät der passenden Art anlegen (Werkseinstellungen; die Werte setzt [`Instanz::neu`]).
pub fn geraet_bauen(art: EigenArt, abtastrate: f64, max_block: usize) -> Box<dyn Geraet> {
    match art {
        EigenArt::KanalEq => Box::new(eq::KanalEq::neu(abtastrate, max_block)),
        EigenArt::Kompressor => Box::new(kompressor::Kompressor::neu(abtastrate, max_block)),
        EigenArt::Werkzeug => Box::new(werkzeug::KanalWerkzeug::neu(abtastrate, max_block)),
        EigenArt::Limiter => Box::new(limiter::Limiter::neu(abtastrate, max_block)),
        EigenArt::Multiband => Box::new(multiband::Multiband::neu(abtastrate, max_block)),
        EigenArt::Sampler => Box::new(sampler::Sampler::neu(abtastrate, None)),
        EigenArt::Clipper => Box::new(clipper::Clipper::neu(abtastrate, max_block)),
        EigenArt::Transient => Box::new(transient::TransientShaper::neu(abtastrate, max_block)),
        EigenArt::AufAb => Box::new(aufab::AufAb::neu(abtastrate, max_block)),
        EigenArt::LfoTool => Box::new(lfo::LfoTool::neu(abtastrate, None)),
        EigenArt::Reverb => Box::new(reverb::Reverb::neu(abtastrate, max_block)),
        EigenArt::Delay => Box::new(delay::Delay::neu(abtastrate, max_block)),
        EigenArt::Chorus => Box::new(chorus::Chorus::neu(abtastrate, max_block)),
        EigenArt::Flanger => Box::new(flanger::Flanger::neu(abtastrate, max_block)),
        EigenArt::Phaser => Box::new(phaser::Phaser::neu(abtastrate, max_block)),
        EigenArt::Analyse => Box::new(analyse::Analyse::neu(abtastrate, max_block)),
    }
}

/// Latenz in Samples, die ein Gerät mit diesen Einstellungen bei dieser Abtastrate meldet. Die
/// Engine baut den Graphen neu, wenn sich der Wert ändert (Latenzausgleich).
pub fn latenz(g: &EigenGeraet, abtastrate: f64) -> usize {
    match g {
        // hängt beim Limiter nur an der Abtastrate, an keiner Einstellung
        EigenGeraet::Limiter(_) => limiter::latenz_samples(abtastrate),
        // Kanal-EQ: je nach Phasenmodus und Auflösung (OSY-59)
        EigenGeraet::KanalEq(e) => e.latenz(abtastrate),
        EigenGeraet::Multiband(e) => multiband::latenz_samples(e, abtastrate),
        // Clipper: nur mit Überabtastung; Transient-Shaper: feste Vorausschau
        EigenGeraet::Clipper(e) => clipper::latenz_samples(e, abtastrate),
        EigenGeraet::Transient(_) => transient::latenz_samples(abtastrate),
        // Flanger: Through-Zero-Referenzdelay (5 ms) für PDC-Latenzausgleich (OSY-139)
        EigenGeraet::Flanger(e) => flanger::latenz_samples(e, abtastrate),
        _ => 0,
    }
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
    /// zuletzt an das Gerät gereichter Wert von [`Geteilt::abhoeren`]
    abhoeren: u32,
    /// 0 = Gerät an, 1 = umgangen; gleitet
    umgehen: f32,
    umgehen_schritt: f32,
    trocken: [Box<[f32]>; 2],
    /// Latenzausgleich für den trockenen Umgehen-Weg (nur bei Geräten mit Latenz > 0 belegt)
    umgehen_ring: [Box<[f32]>; 2],
    umgehen_pos: usize,
    abtastrate: f64,
}

impl Instanz {
    /// Anlegen und alle Werte aus `geteilt` übernehmen. Außerhalb des Audio-Threads aufrufen.
    pub fn neu(geteilt: Arc<Geteilt>, abtastrate: f64, max_block: usize) -> Instanz {
        let abtastrate = if abtastrate.is_finite() { abtastrate.max(1000.0) } else { 48_000.0 };
        let mut geraet: Box<dyn Geraet> = match geteilt.art {
            EigenArt::Sampler => Box::new(sampler::Sampler::neu(abtastrate, geteilt.sampler_bruecke.clone())),
            EigenArt::LfoTool => Box::new(lfo::LfoTool::neu(abtastrate, geteilt.lfo_bruecke.clone())),
            art => geraet_bauen(art, abtastrate, max_block),
        };
        let gesehen = geteilt.version();
        let art = geteilt.art;
        let werte: Box<[f64]> = (0..art.param_anzahl())
            .map(|id| geteilt.soll(id).and_then(|w| param_begrenzen(art, id, w)).unwrap_or(f64::NAN))
            .collect();
        for (id, w) in werte.iter().enumerate() {
            if w.is_finite() {
                geraet.parameter(id as u32, *w);
            }
        }
        geraet.einrasten();
        let umgangen = geteilt.umgangen.load(Ordering::Relaxed);
        let lat = geraet.latenz();
        let ring_len = if lat > 0 { lat } else { 0 };
        Instanz {
            geraet,
            geteilt,
            gesehen,
            werte,
            abhoeren: 0,
            umgehen: if umgangen { 1.0 } else { 0.0 },
            umgehen_schritt: (1.0 / (UMGEHEN_BLENDE_S * abtastrate)) as f32,
            trocken: [vec![0.0; max_block].into_boxed_slice(), vec![0.0; max_block].into_boxed_slice()],
            umgehen_ring: [vec![0.0; ring_len].into_boxed_slice(), vec![0.0; ring_len].into_boxed_slice()],
            umgehen_pos: 0,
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
        if !normiert.is_finite() {
            return;
        }
        if let Some(b) = param_bereich(self.geteilt.art, id) {
            let w = b.wert(normiert.clamp(0.0, 1.0));
            if w.is_finite() {
                self.geraet.parameter(id, w);
            }
        }
    }

    /// Audio-Thread: Zustand löschen (z. B. nach einem Sprung im Transport).
    pub fn zuruecksetzen(&mut self) {
        self.geraet.zuruecksetzen();
        self.umgehen_ring[0].fill(0.0);
        self.umgehen_ring[1].fill(0.0);
        self.umgehen_pos = 0;
    }

    /// Audio-Thread: MIDI-Ereignis zeitgenau zustellen (Instrumente).
    #[inline]
    pub fn midi(&mut self, daten: [u8; 3]) {
        self.geraet.midi(daten);
    }

    /// Audio-Thread: Transport-Kontext setzen (Tempo für LFO-Sync).
    #[inline]
    pub fn transport(&mut self, bpm: f64, spielt: bool, schlag: f64) {
        self.geraet.transport(bpm, spielt, schlag);
    }

    /// Audio-Thread: alle laufenden Noten weich ausklingen lassen.
    #[inline]
    pub fn alle_noten_aus(&mut self) {
        self.geraet.alle_noten_aus();
    }

    /// Audio-Thread: abgelöste Heap-Daten zur Freigabe im Nicht-Audio-Thread abholen.
    #[inline]
    pub fn muell_abholen(&mut self) -> Option<Box<dyn std::any::Any + Send>> {
        self.geraet.muell_abholen()
    }

    /// Audio-Thread: einen Block an Ort und Stelle rechnen (höchstens `max_block` Samples).
    pub fn prozess(&mut self, l: &mut [f32], r: &mut [f32], sidechain: Option<[&[f32]; 2]>) {
        let n = l.len().min(r.len()).min(self.trocken[0].len());
        let (l, r) = (&mut l[..n], &mut r[..n]);
        let sidechain = sidechain.map(|[a, b]| [&a[..n.min(a.len())], &b[..n.min(b.len())]]).filter(|[a, b]| a.len() == n && b.len() == n);
        let geteilt = &*self.geteilt;
        let az = &geteilt.anzeige;
        let abhoeren = geteilt.abhoeren.load(Ordering::Relaxed);
        if abhoeren != self.abhoeren {
            self.abhoeren = abhoeren;
            self.geraet.abhoeren(abhoeren);
        }
        // Parameter aus dem Modell: nur was sich dort geändert hat
        let version = geteilt.version();
        if version != self.gesehen {
            self.gesehen = version;
            let art = geteilt.art;
            for (id, alt) in self.werte.iter_mut().enumerate() {
                let Some(roh) = geteilt.soll(id as u32) else { continue };
                let Some(w) = param_begrenzen(art, id as u32, roh) else { continue };
                if w.to_bits() != alt.to_bits() {
                    *alt = w;
                    self.geraet.parameter(id as u32, w);
                }
            }
        }
        if n == 0 {
            return;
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
        // Bei Geräten mit Latenz immer den verzögerten trockenen Weg mitführen, damit Umgehen
        // exakt phasengleich und PDC-synchron bleibt.
        let ring_len = self.umgehen_ring[0].len();
        if ring_len > 0 {
            let mut pos = self.umgehen_pos;
            for i in 0..n {
                self.trocken[0][i] = self.umgehen_ring[0][pos];
                self.trocken[1][i] = self.umgehen_ring[1][pos];
                self.umgehen_ring[0][pos] = l[i];
                self.umgehen_ring[1][pos] = r[i];
                pos += 1;
                if pos == ring_len {
                    pos = 0;
                }
            }
            self.umgehen_pos = pos;
        }
        let umgangen = geteilt.umgangen.load(Ordering::Relaxed);
        let ziel = if umgangen { 1.0 } else { 0.0 };
        if self.umgehen == 1.0 && ziel == 1.0 {
            if ring_len > 0 {
                l.copy_from_slice(&self.trocken[0][..n]);
                r.copy_from_slice(&self.trocken[1][..n]);
            }
        } else if self.umgehen == ziel {
            self.geraet.prozess(l, r, sidechain, az);
        } else {
            // Übergang: trocken (bei Latenz > 0 schon verzögert) und bearbeitet überblenden
            if ring_len == 0 {
                self.trocken[0][..n].copy_from_slice(l);
                self.trocken[1][..n].copy_from_slice(r);
            }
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

    /// Der Abhör-Wunsch der Oberfläche kommt beim Gerät an, einmal je Änderung.
    #[test]
    fn abhoeren_wird_an_das_geraet_gereicht() {
        let g = EigenArt::KanalEq.standard();
        let t = Geteilt::neu(&g);
        let mut inst = Instanz::neu(t.clone(), 48_000.0, 64);
        let (mut l, mut r) = ([0.1f32; 64], [0.1f32; 64]);
        inst.prozess(&mut l, &mut r, None);
        assert_eq!(inst.abhoeren, 0);
        let code = eq::abhoeren_code(3, eq::Abhoeren::Ausloeser);
        assert_eq!(eq::abhoeren_zerlegen(code), Some((3, eq::Abhoeren::Ausloeser)));
        assert_eq!(eq::abhoeren_zerlegen(eq::abhoeren_code(0, eq::Abhoeren::Band)), Some((0, eq::Abhoeren::Band)));
        assert_eq!(eq::abhoeren_zerlegen(0), None);
        t.abhoeren.store(code, Ordering::Relaxed);
        inst.prozess(&mut l, &mut r, None);
        assert_eq!(inst.abhoeren, code);
        t.abhoeren.store(0, Ordering::Relaxed);
        inst.prozess(&mut l, &mut r, None);
        assert_eq!(inst.abhoeren, 0);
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

    #[test]
    fn zentrale_parameter_begrenzung_klemmt_und_heilt_nicht_endliche_werte() {
        use osynth_modell::{EqEinstellung, WerkzeugEinstellung, werkzeug_param};

        // Out-of-range finite Werte werden beim Abgleichen auf param_bereich geklemmt
        let eq = EigenGeraet::KanalEq(EqEinstellung { ausgang_db: 1e6, skalierung: -5.0, ..Default::default() });
        let t_eq = Geteilt::neu(&eq);
        assert_eq!(t_eq.soll(eq_param::AUSGANG), Some(36.0));
        assert_eq!(t_eq.soll(eq_param::SKALIERUNG), Some(0.0));

        // Nicht-endliche Werte fallen auf den Standardwert zurück (kein NaN im soll-Slot)
        let wz = EigenGeraet::Werkzeug(WerkzeugEinstellung { gain_db: f64::NAN, breite: f64::INFINITY, balance: f64::NEG_INFINITY, ..Default::default() });
        let t_wz = Geteilt::neu(&wz);
        assert_eq!(t_wz.soll(werkzeug_param::GAIN), Some(0.0));
        assert_eq!(t_wz.soll(werkzeug_param::BREITE), Some(1.0));
        assert_eq!(t_wz.soll(werkzeug_param::BALANCE), Some(0.0));
    }
}
