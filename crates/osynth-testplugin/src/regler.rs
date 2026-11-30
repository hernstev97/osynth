//! Test-Instrumente für MIDI-Regler (OSY-24): machen CC, Pitchbend, Aftertouch und Sustain
//! messbar bzw. hörbar. Alle haben einen Noten-Eingang, keinen Audio-Eingang und einen
//! Stereo-Ausgang. Jedes Ereignis wirkt genau ab seinem Sample im Block.
//!
//! Mess-Instrumente (der Ausgang ist der zuletzt empfangene Wert als Gleichspannung):
//!
//! | ID | links | rechts |
//! |---|---|---|
//! | `osynth.test.regler-pb` | Pitchbend −1 … +1 (Mitte 0) | Kanal-Aftertouch 0 … 1 |
//! | `osynth.test.regler-cc` | CC 1 (Modulation) 0 … 1 | CC 64 (Sustain) 0 … 1 |
//! | `osynth.test.regler-cc2` | CC 11 (Expression), Start 1 | CC 74, Start 0 |
//! | `osynth.test.ausdruck` | Tuning in Halbtönen / 2 | Pressure 0 … 1 |
//! | `osynth.test.ausdruck-noten` | klingende Noten / 8 | Vibrato 0 … 1 |
//!
//! Die ersten drei melden nur den MIDI-Dialekt an, die beiden „ausdruck“ nur den CLAP-Dialekt
//! (Noten und Noten-Expression, kein MIDI): Damit lässt sich prüfen, dass der Host Pitchbend,
//! Aftertouch und Controller dann als Noten-Expression schickt und das Haltepedal selbst
//! nachbildet.
//!
//! `osynth.test.regler-synth` ist ein einfacher Sinus-Synth (MIDI-Dialekt): Pitchbend ±2
//! Halbtöne, Sustain hält losgelassene Noten, Expression (CC 11) ist die Lautstärke. Ohne
//! Hüllkurve, damit sich Tonhöhe und Dauer genau messen lassen.
use clack_extensions::audio_ports::{AudioPortFlags, AudioPortInfo, AudioPortInfoWriter, AudioPortType, PluginAudioPorts, PluginAudioPortsImpl};
use clack_extensions::note_ports::{NoteDialect, NoteDialects, NotePortInfo, NotePortInfoWriter, PluginNotePorts, PluginNotePortsImpl};
use clack_plugin::events::event_types::NoteExpressionType;
use clack_plugin::events::spaces::CoreEventSpace;
use clack_plugin::prelude::*;

pub const ID_REGLER_PB: &str = "osynth.test.regler-pb";
pub const ID_REGLER_CC: &str = "osynth.test.regler-cc";
pub const ID_REGLER_CC2: &str = "osynth.test.regler-cc2";
pub const ID_REGLER_SYNTH: &str = "osynth.test.regler-synth";
pub const ID_AUSDRUCK: &str = "osynth.test.ausdruck";
pub const ID_AUSDRUCK_NOTEN: &str = "osynth.test.ausdruck-noten";

/// Pitchbend-Bereich des Synths in Halbtönen (nach oben und unten)
pub const SYNTH_BEND: f64 = 2.0;
/// Amplitude einer Note des Synths bei Anschlag 127
pub const SYNTH_PEGEL: f32 = 0.25;

pub(crate) const PB: u8 = 0;
pub(crate) const CC: u8 = 1;
pub(crate) const CC2: u8 = 2;
pub(crate) const SYNTH: u8 = 3;
pub(crate) const AUSDRUCK: u8 = 4;
pub(crate) const AUSDRUCK_NOTEN: u8 = 5;

pub struct ReglerPlugin<const M: u8>;

pub struct ReglerHaupt<const M: u8>;

impl<'a, const M: u8> PluginMainThread<'a, ()> for ReglerHaupt<M> {}

impl<const M: u8> PluginAudioPortsImpl for ReglerHaupt<M> {
    fn count(&self, is_input: bool) -> u32 {
        if is_input { 0 } else { 1 }
    }

    fn get(&self, index: u32, is_input: bool, writer: &mut AudioPortInfoWriter) {
        if is_input || index != 0 {
            return;
        }
        writer.set(&AudioPortInfo {
            id: ClapId::new(0),
            name: b"Ausgang",
            channel_count: 2,
            flags: AudioPortFlags::IS_MAIN,
            port_type: Some(AudioPortType::STEREO),
            in_place_pair: None,
        });
    }
}

impl<const M: u8> PluginNotePortsImpl for ReglerHaupt<M> {
    fn count(&self, is_input: bool) -> u32 {
        if is_input { 1 } else { 0 }
    }

    fn get(&self, index: u32, is_input: bool, writer: &mut NotePortInfoWriter) {
        if !is_input || index != 0 {
            return;
        }
        let (dialekte, bevorzugt) = if M == AUSDRUCK || M == AUSDRUCK_NOTEN { (NoteDialects::CLAP, NoteDialect::Clap) } else { (NoteDialects::MIDI, NoteDialect::Midi) };
        writer.set(&NotePortInfo { id: ClapId::new(0), name: b"Noten", supported_dialects: dialekte, preferred_dialect: Some(bevorzugt) });
    }
}

#[derive(Clone, Copy, Default)]
struct Stimme {
    kanal: u8,
    ton: u8,
    /// Taste gedrückt
    an: bool,
    /// Taste losgelassen, klingt wegen des Pedals weiter
    gehalten: bool,
    phase: f64,
    pegel: f32,
}

pub struct ReglerProzessor<const M: u8> {
    sr: f64,
    /// −1 … +1
    pb: f32,
    aftertouch: f32,
    cc: [f32; 128],
    tuning: f32,
    pressure: f32,
    vibrato: f32,
    stimmen: [Stimme; 16],
}

impl<const M: u8> ReglerProzessor<M> {
    fn note_an(&mut self, kanal: u8, ton: u8, anschlag: f32) {
        // dieselbe Taste neu: Stimme wiederverwenden, sonst die erste freie
        let i = self
            .stimmen
            .iter()
            .position(|s| (s.an || s.gehalten) && s.kanal == kanal && s.ton == ton)
            .or_else(|| self.stimmen.iter().position(|s| !s.an && !s.gehalten));
        if let Some(i) = i {
            self.stimmen[i] = Stimme { kanal, ton, an: true, gehalten: false, phase: 0.0, pegel: anschlag * SYNTH_PEGEL };
        }
    }

    fn note_aus(&mut self, kanal: u8, ton: u8) {
        let pedal = self.cc[64] >= 0.5;
        for s in self.stimmen.iter_mut().filter(|s| s.an && s.kanal == kanal && s.ton == ton) {
            s.an = false;
            s.gehalten = pedal && M == SYNTH;
        }
    }

    fn midi(&mut self, d: [u8; 3]) {
        let kanal = d[0] & 0x0F;
        match d[0] & 0xF0 {
            0x90 if d[2] > 0 => self.note_an(kanal, d[1], d[2] as f32 / 127.0),
            0x80 | 0x90 => self.note_aus(kanal, d[1]),
            0xB0 => {
                self.cc[(d[1] & 0x7F) as usize] = d[2] as f32 / 127.0;
                if d[1] == 64 && d[2] < 64 {
                    for s in self.stimmen.iter_mut() {
                        s.gehalten = false;
                    }
                }
                if d[1] == 123 {
                    for s in self.stimmen.iter_mut() {
                        s.an = false;
                        s.gehalten = false;
                    }
                }
            }
            0xD0 => self.aftertouch = d[1] as f32 / 127.0,
            0xE0 => self.pb = ((((d[2] as i32) << 7) | d[1] as i32) - 8192) as f32 / 8192.0,
            _ => {}
        }
    }

    fn ereignis(&mut self, e: &UnknownEvent) {
        match e.as_core_event() {
            Some(CoreEventSpace::Midi(m)) => self.midi(m.data()),
            Some(CoreEventSpace::NoteOn(n)) => {
                let p = n.pckn();
                if let (Some(k), Some(t)) = (p.channel.into_specific(), p.key.into_specific()) {
                    self.note_an(k as u8, t as u8, n.velocity() as f32);
                }
            }
            Some(CoreEventSpace::NoteOff(n)) => {
                let p = n.pckn();
                if let (Some(k), Some(t)) = (p.channel.into_specific(), p.key.into_specific()) {
                    self.note_aus(k as u8, t as u8);
                }
            }
            Some(CoreEventSpace::NoteExpression(x)) => match x.expression_type() {
                Some(NoteExpressionType::Tuning) => self.tuning = x.value() as f32,
                Some(NoteExpressionType::Pressure) => self.pressure = x.value() as f32,
                Some(NoteExpressionType::Vibrato) => self.vibrato = x.value() as f32,
                _ => {}
            },
            _ => {}
        }
    }

    #[inline]
    fn sample(&mut self) -> (f32, f32) {
        match M {
            PB => (self.pb, self.aftertouch),
            CC => (self.cc[1], self.cc[64]),
            CC2 => (self.cc[11], self.cc[74]),
            AUSDRUCK => (self.tuning / 2.0, self.pressure),
            AUSDRUCK_NOTEN => (self.stimmen.iter().filter(|s| s.an || s.gehalten).count() as f32 / 8.0, self.vibrato),
            _ => {
                let bend = self.pb as f64 * SYNTH_BEND;
                let mut x = 0f32;
                for s in self.stimmen.iter_mut().filter(|s| s.an || s.gehalten) {
                    let f = 440.0 * 2f64.powf((s.ton as f64 - 69.0 + bend) / 12.0);
                    x += s.pegel * (s.phase * std::f64::consts::TAU).sin() as f32;
                    s.phase = (s.phase + f / self.sr).fract();
                }
                let x = x * self.cc[11];
                (x, x)
            }
        }
    }
}

impl<'a, const M: u8> PluginAudioProcessor<'a, (), ReglerHaupt<M>> for ReglerProzessor<M> {
    fn activate(_host: HostAudioProcessorHandle<'a>, _main: &ReglerHaupt<M>, _shared: &'a (), cfg: PluginAudioConfiguration) -> Result<Self, PluginError> {
        let mut cc = [0f32; 128];
        cc[11] = 1.0;
        Ok(ReglerProzessor { sr: cfg.sample_rate, pb: 0.0, aftertouch: 0.0, cc, tuning: 0.0, pressure: 0.0, vibrato: 0.0, stimmen: [Stimme::default(); 16] })
    }

    fn process(&mut self, _process: Process, mut audio: Audio, events: Events) -> Result<ProcessStatus, PluginError> {
        let n = audio.frames_count() as usize;
        let (_, aus) = audio.raw_buffers();
        let Some(ausgang) = aus.first() else { return Ok(ProcessStatus::Continue) };
        let kanal = |c: usize| -> Option<&mut [f32]> {
            if ausgang.data32.is_null() || c >= ausgang.channel_count as usize {
                return None;
            }
            let p = unsafe { *ausgang.data32.add(c) };
            (!p.is_null()).then(|| unsafe { std::slice::from_raw_parts_mut(p, n) })
        };
        let (mut l, mut r) = (kanal(0), kanal(1));
        let mut ev = events.input.iter().peekable();
        for i in 0..n {
            while let Some(e) = ev.peek()
                && e.header().time() as usize <= i
            {
                self.ereignis(e);
                ev.next();
            }
            let (a, b) = self.sample();
            if let Some(l) = l.as_deref_mut() {
                l[i] = a;
            }
            if let Some(r) = r.as_deref_mut() {
                r[i] = b;
            }
        }
        // Ereignisse hinter dem Block (sollte es nicht geben) nicht verlieren
        for e in ev {
            self.ereignis(e);
        }
        Ok(ProcessStatus::Continue)
    }
}

impl<const M: u8> Plugin for ReglerPlugin<M> {
    type AudioProcessor<'a> = ReglerProzessor<M>;
    type Shared<'a> = ();
    type MainThread<'a> = ReglerHaupt<M>;

    fn declare_extensions(builder: &mut PluginExtensions<Self>, _shared: Option<&()>) {
        builder.register::<PluginAudioPorts>().register::<PluginNotePorts>();
    }
}
