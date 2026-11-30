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
//! Dazu ein Instrument für die Tests von Tempo-Karte und Varispeed (OSY-23, OSY-22):
//!
//! * `osynth.test.ton`: Sinus je Note (440 Hz · 2^((Note − 69)/12), Pegel 0,25 × Anschlag),
//!   Phase 0 genau am Sample des Note-An, sofort still am Note-Aus. So lässt sich am Ausgang
//!   nachmessen, auf welchem Sample eine Note beginnt und wie hoch sie klingt.
//!
//! Bauen: `cargo build -p osynth-testplugin`; das Bundle ist `target/<profil>/libosynth_testplugin.so`
//! (als `.clap` kopieren oder direkt laden, der Name ist für CLAP egal).
use clack_extensions::audio_ports::{AudioPortFlags, AudioPortInfo, AudioPortInfoWriter, AudioPortType, PluginAudioPorts, PluginAudioPortsImpl};
use clack_extensions::latency::{PluginLatency, PluginLatencyImpl};
use clack_extensions::note_ports::{NoteDialect, NoteDialects, NotePortInfo, NotePortInfoWriter, PluginNotePorts, PluginNotePortsImpl};
use clack_plugin::events::spaces::CoreEventSpace;
use clack_plugin::entry::prelude::*;
use clack_plugin::prelude::*;
use std::ffi::CStr;

pub const ID_DURCH: &str = "osynth.test.sidechain-durch";
pub const ID_DUCKER: &str = "osynth.test.ducker";
pub const ID_VERZOEGERUNG: &str = "osynth.test.verzoegerung";
pub const ID_TON: &str = "osynth.test.ton";
/// Latenz von `osynth.test.verzoegerung` in Samples
pub const VERZOEGERUNG: usize = 64;

const DURCH: u8 = 0;
const DUCKER: u8 = 1;
const VERZ: u8 = 2;
const TON: u8 = 3;

pub struct TestPlugin<const M: u8>;

pub struct Haupt<const M: u8>;

impl<'a, const M: u8> PluginMainThread<'a, ()> for Haupt<M> {}

impl<const M: u8> PluginAudioPortsImpl for Haupt<M> {
    fn count(&self, is_input: bool) -> u32 {
        if M == TON {
            return if is_input { 0 } else { 1 };
        }
        if is_input { 2 } else { 1 }
    }

    fn get(&self, index: u32, is_input: bool, writer: &mut AudioPortInfoWriter) {
        let (name, flags): (&[u8], AudioPortFlags) = match (is_input, index) {
            (_, 0) => (if is_input { b"Eingang" } else { b"Ausgang" }, AudioPortFlags::IS_MAIN),
            (true, 1) => (b"Sidechain", AudioPortFlags::empty()),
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

impl<const M: u8> PluginNotePortsImpl for Haupt<M> {
    fn count(&self, is_input: bool) -> u32 {
        if M == TON && is_input { 1 } else { 0 }
    }

    fn get(&self, index: u32, is_input: bool, writer: &mut NotePortInfoWriter) {
        if M == TON && is_input && index == 0 {
            writer.set(&NotePortInfo { id: ClapId::new(0), name: b"Noten", supported_dialects: NoteDialects::CLAP, preferred_dialect: Some(NoteDialect::Clap) });
        }
    }
}

impl<const M: u8> PluginLatencyImpl for Haupt<M> {
    fn get(&self) -> u32 {
        if M == VERZ { VERZOEGERUNG as u32 } else { 0 }
    }
}

pub struct Prozessor<const M: u8> {
    /// Ringpuffer der Verzögerung (beim Aktivieren reserviert)
    ring: [Vec<f32>; 2],
    pos: usize,
    /// Ton: Abtastrate und klingende Noten (Taste, Phase 0…1, Pegel)
    sr: f64,
    stimmen: Vec<(i16, f64, f32)>,
}

impl<const M: u8> Prozessor<M> {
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

impl<'a, const M: u8> PluginAudioProcessor<'a, (), Haupt<M>> for Prozessor<M> {
    fn activate(_host: HostAudioProcessorHandle<'a>, _main: &Haupt<M>, _shared: &'a (), cfg: PluginAudioConfiguration) -> Result<Self, PluginError> {
        Ok(Prozessor { ring: [vec![0.0; VERZOEGERUNG], vec![0.0; VERZOEGERUNG]], pos: 0, sr: cfg.sample_rate.max(1.0), stimmen: Vec::with_capacity(32) })
    }

    fn process(&mut self, _process: Process, mut audio: Audio, events: Events) -> Result<ProcessStatus, PluginError> {
        let n = audio.frames_count() as usize;
        let (ein, aus) = audio.raw_buffers();
        if M == TON {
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
        Ok(ProcessStatus::Continue)
    }
}

impl<const M: u8> Plugin for TestPlugin<M> {
    type AudioProcessor<'a> = Prozessor<M>;
    type Shared<'a> = ();
    type MainThread<'a> = Haupt<M>;

    fn declare_extensions(builder: &mut PluginExtensions<Self>, _shared: Option<&()>) {
        builder.register::<PluginAudioPorts>().register::<PluginLatency>();
        if M == TON {
            builder.register::<PluginNotePorts>();
        }
    }
}

fn beschreibung(id: &str, name: &str) -> PluginDescriptor {
    PluginDescriptor::new(id, name).with_vendor("OSYNTH Test").with_features([c"audio-effect"])
}

pub struct Eintrag {
    fabrik: PluginFactoryWrapper<Fabrik>,
}

struct Fabrik {
    beschreibungen: [PluginDescriptor; 4],
}

impl Entry for Eintrag {
    fn new(_plugin_path: Option<&CStr>) -> Result<Self, EntryLoadError> {
        Ok(Eintrag {
            fabrik: PluginFactoryWrapper::new(Fabrik {
                beschreibungen: [
                    beschreibung(ID_DURCH, "Sidechain durch"),
                    beschreibung(ID_DUCKER, "Ducker"),
                    beschreibung(ID_VERZOEGERUNG, "Verzögerung 64"),
                    PluginDescriptor::new(ID_TON, "Ton").with_vendor("OSYNTH Test").with_features([c"instrument"]),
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
            DURCH => PluginInstance::new::<TestPlugin<DURCH>>(host_info, d, |_| Ok(()), |_, _| Ok(Haupt)),
            DUCKER => PluginInstance::new::<TestPlugin<DUCKER>>(host_info, d, |_| Ok(()), |_, _| Ok(Haupt)),
            VERZ => PluginInstance::new::<TestPlugin<VERZ>>(host_info, d, |_| Ok(()), |_, _| Ok(Haupt)),
            _ => PluginInstance::new::<TestPlugin<TON>>(host_info, d, |_| Ok(()), |_, _| Ok(Haupt)),
        })
    }
}

clack_export_entry!(Eintrag);
