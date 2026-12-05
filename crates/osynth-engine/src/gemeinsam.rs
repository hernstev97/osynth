//! Was Audio-Thread und Steuerung gemeinsam benutzen: Atomics, Nachrichten, Konstanten.
//!
//! Regel: Alles, was der Audio-Thread hier anfasst, ist frei von Reservierung und Sperre.
use crate::Pegel;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

/// Größter Block, den der Kern auf einmal rechnet (= Größe des gemeinsamen Speichers der Plugins).
pub(crate) const MAX_BLOCK: usize = osynth_ipc::MAX_FRAMES;
/// Gleichzeitig klingende Noten je Spur aus Clips
pub(crate) const MAX_NOTEN_AKTIV: usize = 128;
/// Ausstehende Parameteränderungen je Gerät und Block
pub(crate) const MAX_PARAMETER: usize = 64;
/// Vorhör-Noten, die zwischen zwei Blöcken eintreffen dürfen
pub(crate) const MAX_VORHOEREN: usize = 64;
/// Höchstens so viele Teilstücke (Loop-Sprünge) pro Block
pub(crate) const MAX_STUECKE: usize = 32;
/// Höchstens so viele Audio-Eingänge
pub(crate) const MAX_EINGAENGE: usize = 16;
/// So viele MIDI-Quellen (Geräte-Ports) kann OSYNTH getrennt annehmen (JACK-Ports
/// `midi_in_1` …). Jede Quelle bekommt einen eigenen Port, damit Spuren nach Port filtern.
pub(crate) const MIDI_QUELLEN: usize = 8;
/// Höchstens so viele MIDI-Ereignisse vom Eingang pro Block
pub(crate) const MAX_MIDI_EIN: usize = 512;

/// Standardgrenze des Ausgangsschutzes am Master in dBFS (Entscheidung 1.12.2026: +18 dBFS,
/// einstellbar in den Einstellungen). NaN/Inf-Schutz, Einblendung und Kopfhörer-Deckel bleiben.
pub const SCHUTZ_GRENZE_STANDARD_DB: f64 = 18.0;
/// Untere Grenze der einstellbaren Schutzschwelle in dBFS.
pub const SCHUTZ_GRENZE_MIN_DB: f64 = 0.0;
/// Obere Grenze der einstellbaren Schutzschwelle in dBFS.
pub const SCHUTZ_GRENZE_MAX_DB: f64 = 36.0;

pub(crate) fn schutz_grenze_klemmen(db: f64) -> f64 {
    if db.is_finite() { db.clamp(SCHUTZ_GRENZE_MIN_DB, SCHUTZ_GRENZE_MAX_DB) } else { SCHUTZ_GRENZE_STANDARD_DB }
}

pub(crate) fn schutz_grenze_faktor(db: f64) -> f32 {
    osynth_modell::db_zu_faktor(schutz_grenze_klemmen(db)) as f32
}

/// Ein Gerät, das mehr als +60 dBFS liefert, ist kaputt; sein Kanal wird stumm geschaltet.
pub(crate) const KANAL_GRENZE: f32 = 1000.0;
/// Einblendung beim Start und nach dem Zurücksetzen des Schutzes
pub(crate) const EINBLENDEN_S: f64 = 0.05;

/// f32 als Atomic (Bits in einem AtomicU32).
#[derive(Debug, Default)]
pub(crate) struct AtomicF32(AtomicU32);

impl AtomicF32 {
    pub fn neu(v: f32) -> Self {
        AtomicF32(AtomicU32::new(v.to_bits()))
    }
    #[inline]
    pub fn lesen(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
    #[inline]
    pub fn setzen(&self, v: f32) {
        self.0.store(v.to_bits(), Ordering::Relaxed)
    }
    pub fn tauschen(&self, v: f32) -> f32 {
        f32::from_bits(self.0.swap(v.to_bits(), Ordering::Relaxed))
    }
}

#[derive(Debug, Default)]
pub(crate) struct AtomicF64(AtomicU64);

impl AtomicF64 {
    pub fn neu(v: f64) -> Self {
        AtomicF64(AtomicU64::new(v.to_bits()))
    }
    #[inline]
    pub fn lesen(&self) -> f64 {
        f64::from_bits(self.0.load(Ordering::Relaxed))
    }
    #[inline]
    pub fn setzen(&self, v: f64) {
        self.0.store(v.to_bits(), Ordering::Relaxed)
    }
    pub fn tauschen(&self, v: f64) -> f64 {
        f64::from_bits(self.0.swap(v.to_bits(), Ordering::Relaxed))
    }
}

/// Werte eines Kanals, die sich ohne Neuaufbau ändern (Fader, Pan, Stumm, Solo) und seine Pegel.
/// Überlebt den Neuaufbau des Graphen: die Steuerung hält sie je Kanal-ID.
#[derive(Debug)]
pub(crate) struct KanalSteuerung {
    /// Fader, linear
    pub faktor: AtomicF32,
    /// −1 … +1
    pub pan: AtomicF32,
    /// Hauptausgang stumm (Stumm-Taste oder Solo einer anderen Spur)
    pub stumm_haupt: AtomicBool,
    /// Quelle ist mono (Pan-Gesetz −3 dB statt Balance)
    pub mono: AtomicBool,
    /// Aufnahmebereit: bekommt live gespielte Noten
    pub scharf: AtomicBool,
    /// MIDI-Kanal-Filter für live gespielte Noten: 0 = alle, 1…16
    pub midi_kanal: AtomicU32,
    /// MIDI-Port-Filter: 0 = alle Quellen, q + 1 = nur Quelle q, `u32::MAX` = keine
    /// (gewählter Port ist da, aber nicht verbunden). Fehlt der gewählte Port ganz, steht hier
    /// 0: Die Spur hört solange alle Quellen (af-32, `steuerung::midi_quelle_filter`).
    pub midi_quelle: AtomicU32,
    /// ausgewählte Spur: bekommt das Live-MIDI vom Keyboard
    pub ausgewaehlt: AtomicBool,
    /// Eingang mithören (Audiospur, „I“)
    pub mithoeren: AtomicBool,
    /// Eingang der Spur: erster Kanal und Anzahl (0 = keiner, 1 = mono, 2 = stereo)
    pub ein_erster: AtomicU32,
    pub ein_anzahl: AtomicU32,
    spitze: [AtomicF32; 2],
    summe: [AtomicF64; 2],
    anzahl: AtomicU64,
}

impl KanalSteuerung {
    pub fn neu() -> Self {
        KanalSteuerung {
            faktor: AtomicF32::neu(1.0),
            pan: AtomicF32::neu(0.0),
            stumm_haupt: AtomicBool::new(false),
            mono: AtomicBool::new(false),
            scharf: AtomicBool::new(false),
            midi_kanal: AtomicU32::new(0),
            midi_quelle: AtomicU32::new(0),
            ausgewaehlt: AtomicBool::new(false),
            mithoeren: AtomicBool::new(false),
            ein_erster: AtomicU32::new(0),
            ein_anzahl: AtomicU32::new(0),
            spitze: [AtomicF32::neu(0.0), AtomicF32::neu(0.0)],
            summe: [AtomicF64::neu(0.0), AtomicF64::neu(0.0)],
            anzahl: AtomicU64::new(0),
        }
    }

    /// Maximaler Spitzenpegel seit dem letzten `abholen` (lesend, ohne Zurücksetzen).
    #[inline]
    pub fn spitze_max(&self) -> f32 {
        self.spitze[0].lesen().max(self.spitze[1].lesen())
    }

    /// Audio-Thread: Pegel eines Blocks einrechnen.
    #[inline]
    pub fn messen(&self, l: &[f32], r: &[f32]) {
        for (k, x) in [l, r].into_iter().enumerate() {
            let mut sp = 0f32;
            let mut su = 0f64;
            for &v in x {
                let a = v.abs();
                if a > sp {
                    sp = a;
                }
                su += (v as f64) * (v as f64);
            }
            if sp > self.spitze[k].lesen() {
                self.spitze[k].setzen(sp);
            }
            self.summe[k].setzen(self.summe[k].lesen() + su);
        }
        self.anzahl.fetch_add(l.len() as u64, Ordering::Relaxed);
    }

    /// Steuerung: Pegel seit der letzten Abfrage holen und zurücksetzen.
    pub fn abholen(&self) -> Pegel {
        let n = self.anzahl.swap(0, Ordering::Relaxed).max(1) as f64;
        let mut p = Pegel::default();
        for k in 0..2 {
            p.spitze[k] = self.spitze[k].tauschen(0.0);
            p.rms[k] = (self.summe[k].tauschen(0.0) / n).sqrt() as f32;
        }
        p
    }
}

/// Werte eines Sends.
#[derive(Debug)]
pub(crate) struct SendSteuerung {
    pub faktor: AtomicF32,
    /// aus, Kanal stumm oder durch Solo still
    pub stumm: AtomicBool,
}

impl SendSteuerung {
    pub fn neu() -> Self {
        SendSteuerung { faktor: AtomicF32::neu(0.0), stumm: AtomicBool::new(true) }
    }
}

/// Was der Audio-Thread für die Anzeige veröffentlicht.
#[derive(Debug, Default)]
pub(crate) struct Anzeige {
    pub position: AtomicF64,
    pub spielt: AtomicBool,
    pub nimmt_auf: AtomicBool,
    /// Auslastung des Audio-Threads: Mittel, gehaltene Spitze, Diagnose (OSY-90)
    pub last: crate::last::LastAnzeige,
    pub puffer: AtomicU32,
    /// Generation des Graphen, den der Audio-Thread gerade benutzt
    pub generation: AtomicU64,
    pub schutz: AtomicBool,
    pub aussetzer: AtomicU32,
    pub bloecke: AtomicU64,
    pub verbunden: AtomicBool,
    /// Aufnahme-Samples, die nicht in den Ringpuffer passten
    pub aufnahme_verloren: AtomicU64,
    /// zählt hoch bei jedem Start aus dem Stillstand
    pub starts: AtomicU32,
    /// Auslösungen des Ausgangsschutzes seit Start
    pub ausloesungen: AtomicU32,
    /// Latenz der Plugins bis zum Master (Latenzausgleich), Samples
    pub latenz: AtomicU32,
    /// zuletzt zu Ende gespielter Vorhör-Auftrag (OSY-20)
    pub vorhoer_fertig: AtomicU64,
    /// ID des aktuell im Kern liegenden Vorhör-Puffers (0 = keiner)
    pub vorhoer_aktiv_id: AtomicU64,
    /// Abspielfortschritt des laufenden Vorhörens (0,0…1,0; negativ = aus/wartet)
    pub vorhoer_pos: AtomicF32,
    /// Wartet bei laufendem Transport auf den nächsten Raster-Einsatz
    pub vorhoer_wartet: AtomicBool,
}

/// Transport-Werte aus dem Modell, die sich ohne Neuaufbau ändern.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TransportWerte {
    pub tempo: f64,
    pub zaehler: u8,
    pub nenner: u8,
    pub loop_an: bool,
    pub loop_start: f64,
    pub loop_ende: f64,
    pub klick_an: bool,
    pub klick_faktor: f32,
    pub einzaehler_takte: u8,
}

impl TransportWerte {
    pub fn aus(p: &osynth_modell::Projekt) -> Self {
        let l = p.loop_bereich;
        TransportWerte {
            tempo: if p.tempo.is_finite() && p.tempo > 1.0 { p.tempo.min(999.0) } else { 120.0 },
            zaehler: p.taktart.zaehler.max(1),
            nenner: if p.taktart.nenner == 0 { 4 } else { p.taktart.nenner },
            loop_an: l.an && l.start.is_finite() && l.ende.is_finite() && l.start >= 0.0 && l.ende > l.start,
            loop_start: if l.start.is_finite() { l.start.clamp(0.0, 1e9) } else { 0.0 },
            loop_ende: if l.ende.is_finite() { l.ende.clamp(0.0, 1e9) } else { 0.0 },
            klick_an: p.metronom.an,
            klick_faktor: osynth_modell::db_zu_faktor(p.metronom.pegel_db).min(2.0) as f32,
            einzaehler_takte: p.metronom.einzaehler_takte,
        }
    }

    pub fn schlaege_pro_takt(&self) -> f64 {
        self.zaehler as f64 * 4.0 / self.nenner as f64
    }
}

impl Default for TransportWerte {
    fn default() -> Self {
        TransportWerte::aus(&osynth_modell::Projekt::neu("", 120.0))
    }
}

/// Transport-Befehle an den Audio-Thread.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum KernBefehl {
    Abspielen,
    Stop,
    Aufnahme,
    Springen(f64),
    SchutzZuruecksetzen,
}

/// Befehl für den Recorder-Modus des Samplers im Audio-Thread (`Copy`, keine Allokation).
#[derive(Clone, Copy, Debug)]
pub(crate) struct SamplerAufnahmeBefehl {
    pub generation: u64,
    pub kanal: usize,
    pub geraet: usize,
    pub erster: u16,
    /// 1 = mono, 2 = stereo
    pub anzahl: u8,
    /// `true` = Audio in den Ring aufnehmen, `false` = nur Mithören / Pegel
    pub aufnahme: bool,
    pub mithoeren: bool,
    /// `None` = sofort aufnehmen, `Some(lin)` = erst starten, sobald Spitze ≥ `lin`
    pub schwelle_lin: Option<f32>,
}

/// Steuerung → Audio-Thread.
pub(crate) enum ZuKern {
    Graph(Box<crate::graph::Graph>),
    Clips { generation: u64, kanal: usize, liste: Box<crate::clips::ClipListe> },
    Transport(TransportWerte),
    /// Neue Tempo-Karte (OSY-23); die alte Achse kommt als Müll zurück
    Zeit(Box<crate::zeit::Zeitachse>),
    /// Varispeed wie eine Bandmaschine (OSY-22): Geschwindigkeit, 1 = aus
    Band(f64),
    Befehl(KernBefehl),
    Parameter { generation: u64, kanal: usize, geraet: usize, param_id: u32, wert: f64 },
    Note { generation: u64, kanal: usize, status: u8, d1: u8, d2: u8 },
    /// Kopfhörer-Modus: Lautstärkedeckel am Ausgang (linear); Schutzgrenze bleibt separat
    Kopfhoerer { an: bool, deckel: f32 },
    /// Grenze des Ausgangsschutzes am Master (linear, aus dBFS)
    SchutzGrenze(f32),
    /// Aufnahme-Latenzausgleich (ohne Plugin-Latenz), Samples: Audio = Eingang + Ausgang
    /// des Audio-Geräts + Korrektur, MIDI = MIDI-Eingang + Ausgang
    AufnahmeLatenz { audio: i64, midi: i64 },
    /// Auto-Input-Monitoring: Spur mit R hört den Eingang nur während der Aufnahme
    AutoMithoeren(bool),
    /// Vorhören (OSY-20): fertiger Puffer, `None` = Stopp
    Vorhoeren(Option<Box<crate::vorhoeren::VorhoerPuffer>>),
    /// Loop-Schalter fürs laufende Vorhören umschalten
    VorhoerLoop(bool),
    /// Vorhör-Lautstärke (linear)
    VorhoerPegel(f32),
    /// Drum-Kit einer Spur (OSY-26): neue Definition (Klänge, Samples, Lautstärke, Pan, Tonhöhe)
    Kit { generation: u64, kanal: usize, kit: Box<crate::drumkit::KitDef> },
    /// Automation eines Kanals (OSY-21): neue Liste, `None` = keine wirksame Kurve mehr
    Automation { generation: u64, kanal: usize, liste: Option<Box<crate::automation::AutoKanal>> },
    /// Sampler-Recorder (OSY-99 / OSY-74): `None` = aus (Eingang zu)
    SamplerAufnahme(Option<SamplerAufnahmeBefehl>),
}

/// Was der Audio-Thread zurückgibt, damit es außerhalb freigegeben wird.
pub(crate) enum Muell {
    Graph(#[allow(dead_code)] Box<crate::graph::Graph>),
    Clips(#[allow(dead_code)] Box<crate::clips::ClipListe>),
    Vorhoeren(#[allow(dead_code)] Box<crate::vorhoeren::VorhoerPuffer>),
    Kit(#[allow(dead_code)] Box<crate::drumkit::KitDef>),
    Automation(#[allow(dead_code)] Box<crate::automation::AutoKanal>),
    Zeit(#[allow(dead_code)] Box<crate::zeit::Zeitachse>),
    /// Beliebiger abgelöster Speicher aus eigenen Geräten (z. B. `SamplerDaten`)
    Any(#[allow(dead_code)] Box<dyn std::any::Any + Send>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SchutzArt {
    NaN,
    Inf,
    Pegel,
}

/// Meldung des Ausgangsschutzes aus dem Audio-Thread (ohne Text: der entsteht in der Steuerung).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SchutzMeldung {
    pub generation: u64,
    /// Index des Kanals im Graphen
    pub kanal: usize,
    /// Index des Geräts in der Kette, `None` = Kanal selbst
    pub geraet: Option<usize>,
    pub art: SchutzArt,
    /// Spitze (linear), bei `Pegel`
    pub wert: f32,
}

/// Audio-Thread → Steuerung.
pub(crate) enum VonKern {
    Muell(Muell),
    Schutz(SchutzMeldung),
    /// Aufnahme beginnt (nach dem Einzähler) bei Schlag `schlag`; `frame` = Zähler der Eingangs-Frames
    AufnahmeStart { schlag: f64, midi_schlag: f64, frame: u64 },
    /// `ende` = Aufnahme vorbei (sonst nur Ende eines Durchgangs, z. B. Loop-Sprung)
    AufnahmeStop { schlag: f64, frame: u64, ende: bool },
    /// Sampler-Recorder beendet: so viele Frames wurden in den Ring geschrieben
    SamplerAufnahmeStop { frames: u64 },
    /// live gespielt während der Aufnahme
    MidiEin { schlag: f64, daten: [u8; 3], quelle: u8 },
}

/// Ein MIDI-Ereignis vom Eingang (z. B. JACK).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MidiEin {
    /// Sample im Block
    pub offset: u32,
    pub daten: [u8; 3],
    /// Von welcher MIDI-Quelle (Index des JACK-Ports `midi_in_<q+1>`), 0 ohne Gerät
    pub quelle: u8,
}

impl MidiEin {
    pub fn neu(offset: u32, daten: [u8; 3]) -> MidiEin {
        MidiEin { offset, daten, quelle: 0 }
    }
}

/// Port-Filter einer Spur prüfen (`KanalSteuerung::midi_quelle`).
#[inline]
pub(crate) fn quelle_passt(filter: u32, quelle: u8) -> bool {
    filter == 0 || filter == quelle as u32 + 1
}

/// `Vec::push` nur, wenn Platz ist (reserviert nie).
#[inline]
pub(crate) fn schieben<T>(v: &mut Vec<T>, x: T) -> bool {
    if v.len() < v.capacity() {
        v.push(x);
        true
    } else {
        false
    }
}

/// Monotone Uhr in ns.
#[inline]
pub(crate) fn jetzt_ns() -> u64 {
    osynth_ipc::now_ns()
}
