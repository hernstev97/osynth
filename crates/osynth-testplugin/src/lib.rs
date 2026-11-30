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
//! Dazu die Test-Instrumente für MIDI-Regler (OSY-24) in [`regler`].
//!
//! Bauen: `cargo build -p osynth-testplugin`; das Bundle ist `target/<profil>/libosynth_testplugin.so`
//! (als `.clap` kopieren oder direkt laden, der Name ist für CLAP egal).
use clack_extensions::audio_ports::{AudioPortFlags, AudioPortInfo, AudioPortInfoWriter, AudioPortType, PluginAudioPorts, PluginAudioPortsImpl};
use clack_extensions::latency::{PluginLatency, PluginLatencyImpl};
use clack_plugin::entry::prelude::*;
use clack_plugin::prelude::*;
use std::ffi::CStr;

pub mod regler;

pub const ID_DURCH: &str = "osynth.test.sidechain-durch";
pub const ID_DUCKER: &str = "osynth.test.ducker";
pub const ID_VERZOEGERUNG: &str = "osynth.test.verzoegerung";
/// Latenz von `osynth.test.verzoegerung` in Samples
pub const VERZOEGERUNG: usize = 64;

const DURCH: u8 = 0;
const DUCKER: u8 = 1;
const VERZ: u8 = 2;

pub struct TestPlugin<const M: u8>;

pub struct Haupt<const M: u8>;

impl<'a, const M: u8> PluginMainThread<'a, ()> for Haupt<M> {}

impl<const M: u8> PluginAudioPortsImpl for Haupt<M> {
    fn count(&self, is_input: bool) -> u32 {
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

impl<const M: u8> PluginLatencyImpl for Haupt<M> {
    fn get(&self) -> u32 {
        if M == VERZ { VERZOEGERUNG as u32 } else { 0 }
    }
}

pub struct Prozessor<const M: u8> {
    /// Ringpuffer der Verzögerung (beim Aktivieren reserviert)
    ring: [Vec<f32>; 2],
    pos: usize,
}

impl<'a, const M: u8> PluginAudioProcessor<'a, (), Haupt<M>> for Prozessor<M> {
    fn activate(_host: HostAudioProcessorHandle<'a>, _main: &Haupt<M>, _shared: &'a (), _cfg: PluginAudioConfiguration) -> Result<Self, PluginError> {
        Ok(Prozessor { ring: [vec![0.0; VERZOEGERUNG], vec![0.0; VERZOEGERUNG]], pos: 0 })
    }

    fn process(&mut self, _process: Process, mut audio: Audio, _events: Events) -> Result<ProcessStatus, PluginError> {
        let n = audio.frames_count() as usize;
        let (ein, aus) = audio.raw_buffers();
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
    beschreibungen: [PluginDescriptor; 9],
}

impl Entry for Eintrag {
    fn new(_plugin_path: Option<&CStr>) -> Result<Self, EntryLoadError> {
        Ok(Eintrag {
            fabrik: PluginFactoryWrapper::new(Fabrik {
                beschreibungen: [
                    beschreibung(ID_DURCH, "Sidechain durch"),
                    beschreibung(ID_DUCKER, "Ducker"),
                    beschreibung(ID_VERZOEGERUNG, "Verzögerung 64"),
                    instrument(regler::ID_REGLER_PB, "Regler-Messer Pitchbend"),
                    instrument(regler::ID_REGLER_CC, "Regler-Messer CC 1/64"),
                    instrument(regler::ID_REGLER_CC2, "Regler-Messer CC 11/74"),
                    instrument(regler::ID_REGLER_SYNTH, "Regler-Synth"),
                    instrument(regler::ID_AUSDRUCK, "Ausdruck-Messer"),
                    instrument(regler::ID_AUSDRUCK_NOTEN, "Ausdruck-Messer Noten"),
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
            3 => regler_instanz::<{ regler::PB }>(host_info, d),
            4 => regler_instanz::<{ regler::CC }>(host_info, d),
            5 => regler_instanz::<{ regler::CC2 }>(host_info, d),
            6 => regler_instanz::<{ regler::SYNTH }>(host_info, d),
            7 => regler_instanz::<{ regler::AUSDRUCK }>(host_info, d),
            _ => regler_instanz::<{ regler::AUSDRUCK_NOTEN }>(host_info, d),
        })
    }
}

fn regler_instanz<'a, const M: u8>(host_info: HostInfo<'a>, d: &'a PluginDescriptor) -> PluginInstance<'a> {
    PluginInstance::new::<regler::ReglerPlugin<M>>(host_info, d, |_| Ok(()), |_, _| Ok(regler::ReglerHaupt))
}

clack_export_entry!(Eintrag);
