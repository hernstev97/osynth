//! OSYNTH-Testplugins (CLAP) für deterministische Tests der Sidechain (OSY-1).
//!
//! Ein Bundle mit drei Plugins, alle mit Haupt-Eingang (Stereo), einem Neben-Eingang „Sidechain“
//! (Stereo, kein Haupt-Port) und Haupt-Ausgang (Stereo):
//!
//! * `osynth.test.sidechain-durch`: Ausgang = Neben-Eingang (Haupt-Eingang wird verworfen).
//!   Zeigt genau, was die Engine in den Sidechain schreibt.
//! * `osynth.test.ducker`: Ausgang = Haupt × (1 − min(1, |Sidechain|)), je Sample, ohne Hüllkurve.
//!   Ein einfacher „Kompressor mit Sidechain“: Ohne Sidechain-Signal ist der Faktor genau 1,
//!   der Ausgang also bitgleich zum Eingang.
//! * `osynth.test.verzoegerung`: Ausgang = Haupt-Eingang um 64 Samples verzögert, meldet 64 Samples
//!   Latenz (für den Latenzausgleich über den Sidechain-Weg). Neben-Eingang wird ignoriert.
//!
//! * `osynth.test.pegel` (OSY-21, Automation): Ausgang = Haupt-Eingang × Parameter „Pegel“
//!   (ID 1, 0…1, Standard 1). Der Parameter wirkt **genau ab dem Sample** seines Ereignisses,
//!   ohne Glättung: So lässt sich nachmessen, ob Automation zeitgenau ankommt. Parameter
//!   „Fahrt“ (ID 2): Setzt der Host ihn auf einen Wert über 0, fährt das Plugin selbst den
//!   Pegel in 0,25 s dorthin und meldet das wie ein Dreh am Regler im eigenen Fenster
//!   (Geste Anfang, Werte, Geste Ende). Keine Latenz.
//! Dazu die Test-Instrumente für MIDI-Regler (OSY-24) in [`regler`].
//! Dazu ein Instrument für die Tests von Tempo-Karte und Varispeed (OSY-23, OSY-22):
//!
//! * `osynth.test.ton`: Sinus je Note (440 Hz · 2^((Note − 69)/12), Pegel 0,25 × Anschlag),
//!   Phase 0 genau am Sample des Note-An, sofort still am Note-Aus. So lässt sich am Ausgang
//!   nachmessen, auf welchem Sample eine Note beginnt und wie hoch sie klingt.
//!
//! * `osynth.test.last` (OSY-90): wie `osynth.test.ton`, rechnet aber für jeden Block
//!   [`LAST_MS`] Millisekunden lang (aktives Warten). Damit lässt sich messen, ob mehrere
//!   Plugin-Prozesse gleichzeitig rechnen oder nacheinander.
//!
//! Bauen: `cargo build -p osynth-testplugin`; das Bundle ist `target/<profil>/libosynth_testplugin.so`
//! (als `.clap` kopieren oder direkt laden, der Name ist für CLAP egal).
use clack_extensions::audio_ports::{AudioPortFlags, AudioPortInfo, AudioPortInfoWriter, AudioPortType, PluginAudioPorts, PluginAudioPortsImpl};
use clack_extensions::latency::{PluginLatency, PluginLatencyImpl};
use clack_extensions::params::{ParamDisplayWriter, ParamInfo, ParamInfoFlags, ParamInfoWriter, PluginAudioProcessorParams, PluginMainThreadParams, PluginParams};
use clack_extensions::note_ports::{NoteDialect, NoteDialects, NotePortInfo, NotePortInfoWriter, PluginNotePorts, PluginNotePortsImpl};
use clack_plugin::events::spaces::CoreEventSpace;
use clack_plugin::entry::prelude::*;
use clack_plugin::events::event_types::{ParamGestureBeginEvent, ParamGestureEndEvent, ParamValueEvent};
use clack_plugin::prelude::*;
use clack_plugin::utils::Cookie;
use std::ffi::CStr;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicU64, Ordering};

pub mod regler;

pub const ID_DURCH: &str = "osynth.test.sidechain-durch";
pub const ID_DUCKER: &str = "osynth.test.ducker";
pub const ID_VERZOEGERUNG: &str = "osynth.test.verzoegerung";
pub const ID_PEGEL: &str = "osynth.test.pegel";
/// Parameter-ID „Pegel“ von `osynth.test.pegel`
pub const PARAM_PEGEL: u32 = 1;
/// Parameter-ID „Fahrt“ von `osynth.test.pegel`
pub const PARAM_FAHRT: u32 = 2;
/// Dauer einer Fahrt in Sekunden
pub const FAHRT_S: f64 = 0.25;
pub const ID_TON: &str = "osynth.test.ton";
pub const ID_LAST: &str = "osynth.test.last";
/// OSY-34: Multi-Out-Instrument mit Hauptausgang (Out 1–2) + 2 Stereo-Neben-Ausgängen
/// (Out 3–4, Out 5–6). Note 38 → Out 3–4, Note 42 → Out 5–6, alle übrigen → Main Out 1–2.
pub const ID_MULTIOUT: &str = "osynth.test.multiout";
/// Rechenzeit von `osynth.test.last` je Block, Millisekunden
pub const LAST_MS: u64 = 10;
/// Latenz von `osynth.test.verzoegerung` in Samples
pub const VERZOEGERUNG: usize = 64;

const DURCH: u8 = 0;
const DUCKER: u8 = 1;
const VERZ: u8 = 2;
const PEGEL: u8 = 3;
const TON: u8 = 4;
/// Index in der Liste der Fabrik (hinter den Regler-Instrumenten)
const LAST: u8 = 11;
const MULTIOUT: u8 = 12;

pub struct TestPlugin<const M: u8>;

/// Was Hauptthread und Audio-Thread teilen: der Pegel (f64 als Bits)
pub struct Geteilt {
    pegel: AtomicU64,
}

impl Geteilt {
    fn neu() -> Geteilt {
        Geteilt { pegel: AtomicU64::new(1f64.to_bits()) }
    }
    fn pegel(&self) -> f64 {
        f64::from_bits(self.pegel.load(Ordering::Relaxed))
    }
}

impl<'a> PluginShared<'a> for Geteilt {}

pub struct Haupt<'a, const M: u8> {
    geteilt: &'a Geteilt,
}

impl<'a, const M: u8> PluginMainThread<'a, Geteilt> for Haupt<'a, M> {}

impl<const M: u8> PluginMainThreadParams for Haupt<'_, M> {
    fn count(&self) -> u32 {
        if M == PEGEL { 2 } else { 0 }
    }

    fn get_info(&self, param_index: u32, info: &mut ParamInfoWriter) {
        let (id, name, standard): (u32, &[u8], f64) = match param_index {
            0 => (PARAM_PEGEL, b"Pegel", 1.0),
            1 => (PARAM_FAHRT, b"Fahrt", 0.0),
            _ => return,
        };
        info.set(&ParamInfo {
            id: ClapId::new(id),
            flags: ParamInfoFlags::IS_AUTOMATABLE,
            cookie: Cookie::empty(),
            name,
            module: b"",
            min_value: 0.0,
            max_value: 1.0,
            default_value: standard,
        });
    }

    fn get_value(&self, param_id: ClapId) -> Option<f64> {
        match param_id.get() {
            PARAM_PEGEL => Some(self.geteilt.pegel()),
            PARAM_FAHRT => Some(0.0),
            _ => None,
        }
    }

    fn value_to_text(&self, _param_id: ClapId, value: f64, writer: &mut ParamDisplayWriter) -> std::fmt::Result {
        write!(writer, "{:.0} %", value * 100.0)
    }

    fn text_to_value(&self, _param_id: ClapId, _text: &CStr) -> Option<f64> {
        None
    }

    fn flush(&self, input: &InputEvents, _output: &mut OutputEvents) {
        for e in input.iter() {
            if let Some(CoreEventSpace::ParamValue(p)) = e.as_core_event()
                && p.param_id().map(|i| i.get()) == Some(PARAM_PEGEL)
            {
                self.geteilt.pegel.store(p.value().to_bits(), Ordering::Relaxed);
            }
        }
    }
}

impl<const M: u8> PluginAudioPortsImpl for Haupt<'_, M> {
    fn count(&self, is_input: bool) -> u32 {
        if M == MULTIOUT {
            return if is_input { 0 } else { 3 };
        }
        if M == TON || M == LAST {
            return if is_input { 0 } else { 1 };
        }
        if is_input { 2 } else { 1 }
    }

    fn get(&self, index: u32, is_input: bool, writer: &mut AudioPortInfoWriter) {
        let (name, flags): (&[u8], AudioPortFlags) = match (is_input, index) {
            (_, 0) => (if is_input { b"Eingang" } else { b"Ausgang" }, AudioPortFlags::IS_MAIN),
            (true, 1) => (b"Sidechain", AudioPortFlags::empty()),
            (false, 1) if M == MULTIOUT => (b"Out 3-4", AudioPortFlags::empty()),
            (false, 2) if M == MULTIOUT => (b"Out 5-6", AudioPortFlags::empty()),
            _ => return,
        };
        writer.set(&AudioPortInfo {
            id: ClapId::new(index),
            name,
            channel_count: 2,
            flags,
            port_type: Some(AudioPortType::STEREO),
            in_place_pair: None,
        });
    }
}

impl<const M: u8> PluginNotePortsImpl for Haupt<'_, M> {
    fn count(&self, is_input: bool) -> u32 {
        if (M == TON || M == LAST || M == MULTIOUT) && is_input { 1 } else { 0 }
    }

    fn get(&self, index: u32, is_input: bool, writer: &mut NotePortInfoWriter) {
        if (M == TON || M == LAST || M == MULTIOUT) && is_input && index == 0 {
            writer.set(&NotePortInfo { id: ClapId::new(0), name: b"Noten", supported_dialects: NoteDialects::CLAP, preferred_dialect: Some(NoteDialect::Clap) });
        }
    }
}

impl<const M: u8> PluginLatencyImpl for Haupt<'_, M> {
    fn get(&self) -> u32 {
        if M == VERZ { VERZOEGERUNG as u32 } else { 0 }
    }
}

pub struct Prozessor<'a, const M: u8> {
    /// Ringpuffer der Verzögerung (beim Aktivieren reserviert)
    ring: [Vec<f32>; 2],
    pos: usize,
    geteilt: &'a Geteilt,
    /// Pegel am Anfang des nächsten Blocks
    pegel: f64,
    /// laufende Fahrt: (Ziel, Schritt je Sample, Samples bis zum Ziel)
    fahrt: Option<(f64, f64, usize)>,
    sr: f64,
    /// Ton: klingende Noten (Taste, Phase 0…1, Pegel)
    stimmen: Vec<(i16, f64, f32)>,
}

/// Höchstens so viele Pegel-Änderungen je Block (mehr schickt die Engine nicht)
const MAX_AENDERUNGEN: usize = 128;

impl<const M: u8> Prozessor<'_, M> {
    /// Parameter-Ereignisse lesen: Pegel-Änderungen mit ihrem Sample in `aend`, Fahrt starten.
    fn ereignisse(&mut self, input: &InputEvents, output: &mut OutputEvents, aend: &mut [(u32, f64); MAX_AENDERUNGEN]) -> usize {
        let mut na = 0;
        for e in input.iter() {
            let Some(CoreEventSpace::ParamValue(p)) = e.as_core_event() else { continue };
            match p.param_id().map(|i| i.get()) {
                Some(PARAM_PEGEL) if na < MAX_AENDERUNGEN => {
                    aend[na] = (p.header().time(), p.value());
                    na += 1;
                }
                Some(PARAM_FAHRT) if p.value() > 0.0 && self.fahrt.is_none() => {
                    let dauer = (FAHRT_S * self.sr).round().max(1.0) as usize;
                    self.fahrt = Some((p.value(), (p.value() - self.pegel) / dauer as f64, dauer));
                    let _ = output.try_push(ParamGestureBeginEvent::new(p.header().time(), ClapId::new(PARAM_PEGEL)));
                }
                _ => {}
            }
        }
        na
    }

    /// Fahrt um `n` Samples weiterführen und melden (wie ein Dreh am Regler im Fenster).
    fn fahren(&mut self, n: usize, output: &mut OutputEvents) {
        let Some((ziel, schritt, rest)) = self.fahrt else { return };
        let m = n.min(rest);
        self.pegel = if m == rest { ziel } else { self.pegel + schritt * m as f64 };
        let zeit = (n.saturating_sub(1)) as u32;
        let _ = output.try_push(ParamValueEvent::new(zeit, ClapId::new(PARAM_PEGEL), Pckn::match_all(), self.pegel));
        if m == rest {
            let _ = output.try_push(ParamGestureEndEvent::new(zeit, ClapId::new(PARAM_PEGEL)));
            self.fahrt = None;
        } else {
            self.fahrt = Some((ziel, schritt, rest - m));
        }
    }

    /// Instrument: Noten aus den Ereignissen, Sinus je Note, sample-genau.
    fn ton(&mut self, n: usize, links: &mut [f32], rechts: &mut [f32], events: &Events) {
        let mut ev = events.input.iter().peekable();
        for i in 0..n {
            while let Some(e) = ev.peek() {
                if e.header().time() as usize > i {
                    break;
                }
                match e.as_core_event() {
                    Some(CoreEventSpace::NoteOn(x)) => {
                        let taste = x.as_raw().key;
                        self.stimmen.retain(|s| s.0 != taste);
                        if self.stimmen.len() < self.stimmen.capacity() {
                            self.stimmen.push((taste, 0.0, 0.25 * x.as_raw().velocity as f32));
                        }
                    }
                    Some(CoreEventSpace::NoteOff(x)) => {
                        let taste = x.as_raw().key;
                        self.stimmen.retain(|s| s.0 != taste);
                    }
                    _ => {}
                }
                ev.next();
            }
            let mut x = 0.0f32;
            for s in self.stimmen.iter_mut() {
                x += (std::f64::consts::TAU * s.1).sin() as f32 * s.2;
                s.1 += 440.0 * 2f64.powf((s.0 as f64 - 69.0) / 12.0) / self.sr;
                if s.1 >= 1.0 {
                    s.1 -= 1.0;
                }
            }
            links[i] = x;
            rechts[i] = x;
        }
    }
}

impl<const M: u8> PluginAudioProcessorParams for Prozessor<'_, M> {
    fn flush(&mut self, input: &InputEvents, output: &mut OutputEvents) {
        let mut aend = [(0u32, 0f64); MAX_AENDERUNGEN];
        let na = self.ereignisse(input, output, &mut aend);
        if let Some(&(_, w)) = aend[..na].last() {
            self.pegel = w;
            self.geteilt.pegel.store(w.to_bits(), Ordering::Relaxed);
        }
    }
}

impl<'a, const M: u8> PluginAudioProcessor<'a, Geteilt, Haupt<'a, M>> for Prozessor<'a, M> {
    fn activate(_host: HostAudioProcessorHandle<'a>, _main: &Haupt<'a, M>, shared: &'a Geteilt, cfg: PluginAudioConfiguration) -> Result<Self, PluginError> {
        Ok(Prozessor { ring: [vec![0.0; VERZOEGERUNG], vec![0.0; VERZOEGERUNG]], pos: 0, geteilt: shared, pegel: shared.pegel(), fahrt: None, sr: cfg.sample_rate.max(1.0), stimmen: Vec::with_capacity(32) })
    }

    fn process(&mut self, _process: Process, mut audio: Audio, events: Events) -> Result<ProcessStatus, PluginError> {
        let n = audio.frames_count() as usize;
        let mut aend = [(0u32, 0f64); MAX_AENDERUNGEN];
        let na = if M == PEGEL { self.ereignisse(events.input, events.output, &mut aend) } else { 0 };
        let pegel_anfang = self.pegel;
        let (ein, aus) = audio.raw_buffers();
        if M == MULTIOUT {
            // Note 38 → Port 1 (Out 3-4), Note 42 → Port 2 (Out 5-6), übrige → Port 0 (Main)
            let mut ports: [Option<(&mut [f32], &mut [f32])>; 3] = [None, None, None];
            for (pi, slot) in ports.iter_mut().enumerate() {
                if let Some(b) = aus.get(pi)
                    && !b.data32.is_null()
                    && b.channel_count >= 2
                {
                    let (l, r) = unsafe { (*b.data32, *b.data32.add(1)) };
                    if !l.is_null() && !r.is_null() {
                        *slot = Some(unsafe { (std::slice::from_raw_parts_mut(l, n), std::slice::from_raw_parts_mut(r, n)) });
                    }
                }
            }
            let mut ev = events.input.iter().peekable();
            for i in 0..n {
                while let Some(e) = ev.peek() {
                    if e.header().time() as usize > i {
                        break;
                    }
                    match e.as_core_event() {
                        Some(CoreEventSpace::NoteOn(x)) => {
                            let taste = x.as_raw().key;
                            self.stimmen.retain(|s| s.0 != taste);
                            if self.stimmen.len() < self.stimmen.capacity() {
                                self.stimmen.push((taste, 0.0, 0.25 * x.as_raw().velocity as f32));
                            }
                        }
                        Some(CoreEventSpace::NoteOff(x)) => {
                            let taste = x.as_raw().key;
                            self.stimmen.retain(|s| s.0 != taste);
                        }
                        _ => {}
                    }
                    ev.next();
                }
                let mut sum = [0.0f32; 3];
                for s in self.stimmen.iter_mut() {
                    let ziel = match s.0 {
                        38 => 1,
                        42 => 2,
                        _ => 0,
                    };
                    sum[ziel] += (std::f64::consts::TAU * s.1).sin() as f32 * s.2;
                    s.1 += 440.0 * 2f64.powf((s.0 as f64 - 69.0) / 12.0) / self.sr;
                    if s.1 >= 1.0 {
                        s.1 -= 1.0;
                    }
                }
                for (pi, slot) in ports.iter_mut().enumerate() {
                    if let Some((l, r)) = slot {
                        l[i] = sum[pi];
                        r[i] = sum[pi];
                    }
                }
            }
            return Ok(ProcessStatus::Continue);
        }
        if M == TON || M == LAST {
            if M == LAST {
                // künstliche Rechenzeit: aktiv warten (wie ein rechnendes Plugin, kein Schlaf)
                let t = std::time::Instant::now();
                while t.elapsed() < std::time::Duration::from_millis(LAST_MS) {
                    std::hint::spin_loop();
                }
            }
            let Some(b) = aus.first() else { return Ok(ProcessStatus::Continue) };
            if b.data32.is_null() || b.channel_count < 2 {
                return Ok(ProcessStatus::Continue);
            }
            let (l, r) = unsafe { (*b.data32, *b.data32.add(1)) };
            if l.is_null() || r.is_null() {
                return Ok(ProcessStatus::Continue);
            }
            let (l, r) = unsafe { (std::slice::from_raw_parts_mut(l, n), std::slice::from_raw_parts_mut(r, n)) };
            self.ton(n, l, r, &events);
            return Ok(ProcessStatus::Continue);
        }
        // Rohe Puffer: Kanalzeiger je Port (32 Bit). Fehlt etwas, bleibt der Ausgang still.
        let kanal = |b: &clap_sys::audio_buffer::clap_audio_buffer, c: usize| -> Option<*mut f32> {
            if b.data32.is_null() || c >= b.channel_count as usize {
                return None;
            }
            let p = unsafe { *b.data32.add(c) };
            (!p.is_null()).then_some(p)
        };
        let Some(ausgang) = aus.first() else { return Ok(ProcessStatus::Continue) };
        for c in 0..2 {
            let Some(o) = kanal(ausgang, c) else { continue };
            let o = unsafe { std::slice::from_raw_parts_mut(o, n) };
            let haupt = ein.first().and_then(|b| kanal(b, c)).map(|p| unsafe { std::slice::from_raw_parts(p as *const f32, n) });
            let sc = ein.get(1).and_then(|b| kanal(b, c)).map(|p| unsafe { std::slice::from_raw_parts(p as *const f32, n) });
            match M {
                DURCH => match sc {
                    Some(s) => o.copy_from_slice(s),
                    None => o.fill(0.0),
                },
                DUCKER => {
                    // Pegel des Sidechains über beide Kanäle (wie ein Stereo-verkoppelter Kompressor)
                    let sl = ein.get(1).and_then(|b| kanal(b, 0)).map(|p| unsafe { std::slice::from_raw_parts(p as *const f32, n) });
                    let sr = ein.get(1).and_then(|b| kanal(b, 1)).map(|p| unsafe { std::slice::from_raw_parts(p as *const f32, n) });
                    for i in 0..n {
                        let x = haupt.map(|h| h[i]).unwrap_or(0.0);
                        let p = sl.map(|s| s[i].abs()).unwrap_or(0.0).max(sr.map(|s| s[i].abs()).unwrap_or(0.0));
                        o[i] = x * (1.0 - p.min(1.0));
                    }
                    let _ = sc;
                }
                PEGEL => {
                    // Pegel wirkt genau ab dem Sample seines Ereignisses; eine Fahrt läuft je Sample
                    let mut g = pegel_anfang;
                    let mut k = 0;
                    let fahrt = self.fahrt;
                    for i in 0..n {
                        while k < na && aend[k].0 as usize <= i {
                            g = aend[k].1;
                            k += 1;
                        }
                        if let Some((ziel, schritt, rest)) = fahrt {
                            g = if i + 1 >= rest { ziel } else { pegel_anfang + schritt * (i + 1) as f64 };
                        }
                        o[i] = haupt.map(|h| h[i]).unwrap_or(0.0) * g as f32;
                    }
                }
                _ => {
                    let r = &mut self.ring[c];
                    let mut pos = self.pos;
                    for i in 0..n {
                        let x = haupt.map(|h| h[i]).unwrap_or(0.0);
                        o[i] = r[pos];
                        r[pos] = x;
                        pos = (pos + 1) % VERZOEGERUNG;
                    }
                }
            }
        }
        if M == VERZ {
            self.pos = (self.pos + n) % VERZOEGERUNG;
        }
        if M == PEGEL {
            if let Some(&(_, w)) = aend[..na].last() {
                self.pegel = w;
            }
            self.fahren(n, events.output);
            self.geteilt.pegel.store(self.pegel.to_bits(), Ordering::Relaxed);
        }
        Ok(ProcessStatus::Continue)
    }
}

impl<const M: u8> Plugin for TestPlugin<M> {
    type AudioProcessor<'a> = Prozessor<'a, M>;
    type Shared<'a> = Geteilt;
    type MainThread<'a> = Haupt<'a, M>;

    fn declare_extensions(builder: &mut PluginExtensions<Self>, _shared: Option<&Geteilt>) {
        builder.register::<PluginAudioPorts>().register::<PluginLatency>();
        if M == PEGEL {
            builder.register::<PluginParams>();
        }
        if M == TON || M == LAST || M == MULTIOUT {
            builder.register::<PluginNotePorts>();
        }
    }
}

fn beschreibung(id: &str, name: &str) -> PluginDescriptor {
    PluginDescriptor::new(id, name).with_vendor("OSYNTH Test").with_features([c"audio-effect"])
}

fn instrument(id: &str, name: &str) -> PluginDescriptor {
    PluginDescriptor::new(id, name).with_vendor("OSYNTH Test").with_features([c"instrument"])
}

pub struct Eintrag {
    fabrik: PluginFactoryWrapper<Fabrik>,
}

struct Fabrik {
    beschreibungen: [PluginDescriptor; 13],
}

impl Entry for Eintrag {
    fn new(_plugin_path: Option<&CStr>) -> Result<Self, EntryLoadError> {
        Ok(Eintrag {
            fabrik: PluginFactoryWrapper::new(Fabrik {
                beschreibungen: [
                    beschreibung(ID_DURCH, "Sidechain durch"),
                    beschreibung(ID_DUCKER, "Ducker"),
                    beschreibung(ID_VERZOEGERUNG, "Verzögerung 64"),
                    beschreibung(ID_PEGEL, "Pegel"),
                    instrument(ID_TON, "Ton"),
                    instrument(regler::ID_REGLER_PB, "Regler-Messer Pitchbend"),
                    instrument(regler::ID_REGLER_CC, "Regler-Messer CC 1/64"),
                    instrument(regler::ID_REGLER_CC2, "Regler-Messer CC 11/74"),
                    instrument(regler::ID_REGLER_SYNTH, "Regler-Synth"),
                    instrument(regler::ID_AUSDRUCK, "Ausdruck-Messer"),
                    instrument(regler::ID_AUSDRUCK_NOTEN, "Ausdruck-Messer Noten"),
                    instrument(ID_LAST, "Last"),
                    instrument(ID_MULTIOUT, "Multi-Out"),
                ],
            }),
        })
    }

    fn declare_factories<'a>(&'a self, builder: &mut EntryFactories<'a>) {
        builder.register_factory(&self.fabrik);
    }
}

impl PluginFactoryImpl for Fabrik {
    fn plugin_count(&self) -> u32 {
        self.beschreibungen.len() as u32
    }

    fn plugin_descriptor(&self, index: u32) -> Option<&PluginDescriptor> {
        self.beschreibungen.get(index as usize)
    }

    fn create_plugin<'a>(&'a self, host_info: HostInfo<'a>, plugin_id: &CStr) -> Option<PluginInstance<'a>> {
        let i = self.beschreibungen.iter().position(|d| d.id() == Some(plugin_id))?;
        let d = &self.beschreibungen[i];
        Some(match i as u8 {
            DURCH => PluginInstance::new::<TestPlugin<DURCH>>(host_info, d, |_| Ok(Geteilt::neu()), |_, g| Ok(Haupt { geteilt: g })),
            DUCKER => PluginInstance::new::<TestPlugin<DUCKER>>(host_info, d, |_| Ok(Geteilt::neu()), |_, g| Ok(Haupt { geteilt: g })),
            VERZ => PluginInstance::new::<TestPlugin<VERZ>>(host_info, d, |_| Ok(Geteilt::neu()), |_, g| Ok(Haupt { geteilt: g })),
            PEGEL => PluginInstance::new::<TestPlugin<PEGEL>>(host_info, d, |_| Ok(Geteilt::neu()), |_, g| Ok(Haupt { geteilt: g })),
            TON => PluginInstance::new::<TestPlugin<TON>>(host_info, d, |_| Ok(Geteilt::neu()), |_, g| Ok(Haupt { geteilt: g })),
            5 => regler_instanz::<{ regler::PB }>(host_info, d),
            6 => regler_instanz::<{ regler::CC }>(host_info, d),
            7 => regler_instanz::<{ regler::CC2 }>(host_info, d),
            8 => regler_instanz::<{ regler::SYNTH }>(host_info, d),
            9 => regler_instanz::<{ regler::AUSDRUCK }>(host_info, d),
            10 => regler_instanz::<{ regler::AUSDRUCK_NOTEN }>(host_info, d),
            LAST => PluginInstance::new::<TestPlugin<LAST>>(host_info, d, |_| Ok(Geteilt::neu()), |_, g| Ok(Haupt { geteilt: g })),
            _ => PluginInstance::new::<TestPlugin<MULTIOUT>>(host_info, d, |_| Ok(Geteilt::neu()), |_, g| Ok(Haupt { geteilt: g })),
        })
    }
}

fn regler_instanz<'a, const M: u8>(host_info: HostInfo<'a>, d: &'a PluginDescriptor) -> PluginInstance<'a> {
    PluginInstance::new::<regler::ReglerPlugin<M>>(host_info, d, |_| Ok(()), |_, _| Ok(regler::ReglerHaupt))
}

clack_export_entry!(Eintrag);
