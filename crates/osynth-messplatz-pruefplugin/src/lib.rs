//! # osynth-messplatz-pruefplugin – die Prüfgeräte des Messplatzes als CLAP-Plugin (OSY-63)
//!
//! Der Messplatz misst fremde Plugins durch den Plugin-Prozess (`osynth-plugin-worker`). Damit
//! die Prüfreihe denselben Weg nimmt, stecken die Prüfgeräte aus
//! [`osynth_messplatz::referenz`] hier in einem CLAP-Plugin: Stereo ein, Stereo aus, gerechnet
//! von genau demselben Code wie der `ReferenzKandidat`.
//!
//! ## Bauen und Laden
//!
//! ```text
//! OSYNTH_THIRD_PARTY=<projekt>/third_party cargo build -p osynth-messplatz-pruefplugin
//! ```
//!
//! Das Bundle ist `target/<profil>/libosynth_messplatz_pruefplugin.so` (direkt laden oder als
//! `.clap` kopieren, der Name ist für CLAP egal). Kandidat im Messplatz:
//! `clap:<pfad>/libosynth_messplatz_pruefplugin.so#osynth.messplatz.pruefgeraet`.
//!
//! ## Plugins im Bundle
//!
//! | ID | Inhalt |
//! |---|---|
//! | [`ID_PRUEFGERAET`] `osynth.messplatz.pruefgeraet` | jedes Prüfgerät, einstellbar über Zustand und Parameter; Werkseinstellung Durchleitung |
//! | [`ID_VERZOEGERUNG_1`], [`ID_VERZOEGERUNG_64`], [`ID_VERZOEGERUNG_1000`], [`ID_VERZOEGERUNG_4097`] `osynth.messplatz.verzoegerung-<N>` | feste Verzögerung um N Samples, meldet N Samples Latenz ab dem Laden; keine Parameter, kein Zustand |
//!
//! ## Einstellen
//!
//! * **Zustand** (CLAP `state`): der Inhalt ist das JSON einer
//!   [`Referenz`](osynth_messplatz::referenz::Referenz), z. B.
//!   `{"geraet":"glocke","f0":1000.0,"q":0.71,"gain_db":6.0}`. Die Zahlen kommen auf das Bit
//!   genau an. Laden stellt alle Parameter auf die Werkseinstellung und dann auf die Felder der
//!   Beschreibung; das Gerät beginnt mit leerem Zustand. Abgelehnt wird, was kein solches JSON
//!   ist, was außerhalb der Parameterbereiche liegt und – sobald die Abtastrate bekannt ist – was
//!   kein gültiges Gerät ergibt (der Grund steht im Protokoll des Plugin-Prozesses).
//! * **Parameter** ([`parameter`]): Geräteart ([`PARAM_GERAET`]) und je Feld ein Parameter mit
//!   fester ID. Ein Parameter-Ereignis wirkt ohne Glättung ab seinem Sample. Ändert es die
//!   Beschreibung des Geräts, beginnt das Gerät dort mit leerem Zustand. Ergeben die Werte kein
//!   gültiges Gerät, ist der Ausgang still ([`Rechner`]).
//!
//! Umstellen reserviert im Audio-Thread keinen Speicher: Der Vorrat für die längste Verzögerung
//! ([`MAX_SAMPLES`] Samples je Kanal) wird beim Aktivieren geholt.
//!
//! ## Latenz
//!
//! Das Plugin meldet die Latenz seiner Einstellung: N bei der Verzögerung, sonst 0.
//!
//! * Die festen Plugins `osynth.messplatz.verzoegerung-<N>` haben ihre Latenz schon beim Laden.
//!   Der Plugin-Prozess liest sie direkt nach dem Aktivieren, noch bevor er sich bereit meldet;
//!   `Header::plugin_latency` stimmt also ab dem ersten Augenblick. **Das ist der Weg für die
//!   Prüfreihe.**
//! * Beim einstellbaren Plugin ändert sich die Latenz mit der Einstellung. Nach dem Laden eines
//!   Zustands ruft es sofort `latency.changed()` des Hosts; ändert ein Parameter-Ereignis die
//!   Latenz, bittet der Audio-Thread um `on_main_thread` und meldet es von dort. Der
//!   Plugin-Prozess liest den neuen Wert in seiner nächsten Runde der Ereignisschleife (alle
//!   10 ms) und schreibt ihn nach `Header::plugin_latency`. Zwischen der Antwort auf „Zustand
//!   setzen“ und diesem Augenblick steht dort noch der alte Wert; wer diesen Weg nimmt, wartet,
//!   bis der erwartete Wert dasteht.
//!
//!   CLAP erlaubt `latency.changed()` streng genommen nur während `activate` und verlangt sonst
//!   `request_restart`. Der Plugin-Prozess hält das Plugin bei einem Neustart aber an und reicht
//!   Blöcke so lange unbearbeitet durch; für eine Messung wäre das schlimmer als ein Latenzwert,
//!   der einen Augenblick später ankommt. Das Plugin ist nur für diesen Host gedacht.
use clack_extensions::audio_ports::{AudioPortFlags, AudioPortInfo, AudioPortInfoWriter, AudioPortType, PluginAudioPorts, PluginAudioPortsImpl};
use clack_extensions::latency::{HostLatency, PluginLatency, PluginLatencyImpl};
use clack_extensions::params::{ParamDisplayWriter, ParamInfo, ParamInfoFlags, ParamInfoWriter, PluginAudioProcessorParams, PluginMainThreadParams, PluginParams};
use clack_extensions::state::{PluginState, PluginStateImpl};
use clack_plugin::entry::prelude::*;
use clack_plugin::events::spaces::CoreEventSpace;
use clack_plugin::prelude::*;
use clack_plugin::stream::{InputStream, OutputStream};
use clack_plugin::utils::Cookie;
use osynth_messplatz::referenz::Referenz;
use std::cell::Cell;
use std::ffi::CStr;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

pub mod parameter;
mod rechner;

pub use parameter::*;
pub use rechner::Rechner;

/// Das einstellbare Prüf-Plugin.
pub const ID_PRUEFGERAET: &str = "osynth.messplatz.pruefgeraet";
pub const ID_VERZOEGERUNG_1: &str = "osynth.messplatz.verzoegerung-1";
pub const ID_VERZOEGERUNG_64: &str = "osynth.messplatz.verzoegerung-64";
pub const ID_VERZOEGERUNG_1000: &str = "osynth.messplatz.verzoegerung-1000";
pub const ID_VERZOEGERUNG_4097: &str = "osynth.messplatz.verzoegerung-4097";

/// Die festen Verzögerungen im Bundle: (Samples, Plugin-ID). Es sind die Längen aus
/// `docs/messplatz-toleranzen.md`, Abschnitt 2.
pub const FESTE_VERZOEGERUNGEN: [(u32, &str); 4] = [(1, ID_VERZOEGERUNG_1), (64, ID_VERZOEGERUNG_64), (1000, ID_VERZOEGERUNG_1000), (4097, ID_VERZOEGERUNG_4097)];

/// Plugin-ID der festen Verzögerung um `samples`, falls das Bundle eine hat.
pub fn id_feste_verzoegerung(samples: u32) -> Option<&'static str> {
    FESTE_VERZOEGERUNGEN.iter().find(|(n, _)| *n == samples).map(|(_, id)| *id)
}

/// Name der Bundle-Datei unter `target/<profil>/`.
pub const BUNDLE_DATEI: &str = "libosynth_messplatz_pruefplugin.so";

/// Größter Zustand, den das Plugin liest (eine Beschreibung hat keine 500 Bytes).
const MAX_ZUSTAND: u64 = 65536;

/// `FEST` des einstellbaren Plugins; jeder andere Wert ist die Länge einer festen Verzögerung.
const FREI: u32 = u32::MAX;

/// Das Plugin. `FEST` = [`FREI`]: einstellbar; sonst feste Verzögerung um `FEST` Samples.
pub struct PruefPlugin<const FEST: u32>;

/// Was Hauptthread und Audio-Thread teilen: die Parameterwerte.
///
/// Der Hauptthread schreibt alle Werte auf einmal (Zustand laden) und zählt dabei `folge` hoch,
/// vor dem Schreiben auf ungerade, danach auf gerade. Der Audio-Thread übernimmt sie am
/// nächsten Blockanfang, wenn `folge` gerade ist und sich beim Lesen nicht geändert hat. Der
/// Audio-Thread schreibt einzelne Werte aus Parameter-Ereignissen zurück, damit der Hauptthread
/// den Stand kennt (Anzeige, Zustand sichern, Latenz).
pub struct Geteilt {
    werte: [AtomicU64; ANZAHL],
    folge: AtomicU32,
    /// Abtastrate, sobald aktiviert; 0 davor
    abtastrate: AtomicU32,
}

impl Geteilt {
    fn neu(werte: Werte) -> Geteilt {
        Geteilt { werte: werte.map(|w| AtomicU64::new(w.to_bits())), folge: AtomicU32::new(0), abtastrate: AtomicU32::new(0) }
    }

    fn lesen(&self) -> Werte {
        std::array::from_fn(|i| f64::from_bits(self.werte[i].load(Ordering::Acquire)))
    }

    /// Hauptthread: alle Werte neu schreiben.
    fn schreiben(&self, werte: &Werte) {
        self.folge.fetch_add(1, Ordering::AcqRel);
        for (a, w) in self.werte.iter().zip(werte) {
            a.store(w.to_bits(), Ordering::Release);
        }
        self.folge.fetch_add(1, Ordering::AcqRel);
    }

    /// Audio-Thread: die Werte des Hauptthreads holen, wenn es neue gibt. Wartet nie; ist der
    /// Hauptthread gerade am Schreiben, klappt es beim nächsten Block.
    fn abholen(&self, gesehen: &mut u32) -> Option<Werte> {
        let f = self.folge.load(Ordering::Acquire);
        if f == *gesehen || f % 2 == 1 {
            return None;
        }
        let w = self.lesen();
        if self.folge.load(Ordering::Acquire) != f {
            return None;
        }
        *gesehen = f;
        Some(w)
    }

    fn latenz(&self) -> u32 {
        referenz_aus_werten(&self.lesen()).latenz()
    }
}

impl<'a> PluginShared<'a> for Geteilt {}

/// Fehler beim Laden eines Zustands, mit Grund.
#[derive(Debug)]
struct ZustandFehler(String);

impl std::fmt::Display for ZustandFehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Prüf-Plugin: Zustand abgelehnt: {}", self.0)
    }
}

impl std::error::Error for ZustandFehler {}

pub struct Haupt<'a, const FEST: u32> {
    geteilt: &'a Geteilt,
    host: HostMainThreadHandle<'a>,
    /// der Wert, den der Host zuletzt gelesen hat
    latenz_gelesen: Cell<Option<u32>>,
}

impl<const FEST: u32> Haupt<'_, FEST> {
    /// Dem Host sagen, dass sich die Latenz geändert hat, falls er einen anderen Wert kennt.
    fn latenz_melden(&self) {
        if self.latenz_gelesen.get() != Some(self.geteilt.latenz())
            && let Some(l) = self.host.get_extension::<HostLatency>()
        {
            l.changed(&self.host);
        }
    }
}

impl<'a, const FEST: u32> PluginMainThread<'a, Geteilt> for Haupt<'a, FEST> {
    /// Der Audio-Thread hat darum gebeten: ein Parameter-Ereignis hat die Latenz geändert.
    fn on_main_thread(&self) {
        self.latenz_melden();
    }
}

impl<const FEST: u32> PluginLatencyImpl for Haupt<'_, FEST> {
    fn get(&self) -> u32 {
        let l = self.geteilt.latenz();
        self.latenz_gelesen.set(Some(l));
        l
    }
}

impl<const FEST: u32> PluginStateImpl for Haupt<'_, FEST> {
    fn save(&self, output: &mut OutputStream) -> Result<(), PluginError> {
        let json = serde_json::to_vec(&referenz_aus_werten(&self.geteilt.lesen()))?;
        output.write_all(&json)?;
        Ok(())
    }

    fn load(&self, input: &mut InputStream) -> Result<(), PluginError> {
        let mut daten = Vec::new();
        input.take(MAX_ZUSTAND).read_to_end(&mut daten)?;
        let referenz: Referenz = serde_json::from_slice(&daten).map_err(|e| ZustandFehler(format!("kein JSON einer Prüfgerät-Beschreibung ({e})")))?;
        let werte = werte_aus_referenz(&referenz).map_err(ZustandFehler)?;
        let fs = self.geteilt.abtastrate.load(Ordering::Acquire);
        if fs > 0 {
            referenz.pruefen(fs).map_err(|e| ZustandFehler(format!("{} bei {fs} Hz: {e}", referenz.name())))?;
        }
        self.geteilt.schreiben(&werte);
        self.latenz_melden();
        Ok(())
    }
}

impl<const FEST: u32> PluginMainThreadParams for Haupt<'_, FEST> {
    fn count(&self) -> u32 {
        if FEST == FREI { ANZAHL as u32 } else { 0 }
    }

    fn get_info(&self, param_index: u32, info: &mut ParamInfoWriter) {
        let Some(b) = PARAMETER.get(param_index as usize) else { return };
        let stufen = if b.gestuft { ParamInfoFlags::IS_STEPPED } else { ParamInfoFlags::empty() };
        info.set(&ParamInfo {
            id: ClapId::new(b.id),
            flags: ParamInfoFlags::IS_AUTOMATABLE | stufen,
            cookie: Cookie::empty(),
            name: b.name.as_bytes(),
            module: b"",
            min_value: b.min,
            max_value: b.max,
            default_value: b.standard,
        });
    }

    fn get_value(&self, param_id: ClapId) -> Option<f64> {
        let b = beschreibung(param_id.get())?;
        Some(f64::from_bits(self.geteilt.werte[b.id as usize - 1].load(Ordering::Acquire)))
    }

    fn value_to_text(&self, param_id: ClapId, value: f64, writer: &mut ParamDisplayWriter) -> std::fmt::Result {
        text(param_id.get(), value, writer)
    }

    fn text_to_value(&self, param_id: ClapId, text: &CStr) -> Option<f64> {
        wert_aus_text(param_id.get(), text.to_str().ok()?)
    }

    /// Parameter ohne Audio, im Hauptthread (nur solange das Plugin nicht aktiv ist).
    fn flush(&self, input: &InputEvents, _output: &mut OutputEvents) {
        let mut werte = self.geteilt.lesen();
        let mut geaendert = false;
        for e in input.iter() {
            if let Some(CoreEventSpace::ParamValue(p)) = e.as_core_event()
                && let Some(id) = p.param_id()
                && let Some(w) = begrenzen(id.get(), p.value())
            {
                werte[id.get() as usize - 1] = w;
                geaendert = true;
            }
        }
        if geaendert {
            self.geteilt.schreiben(&werte);
            self.latenz_melden();
        }
    }
}

impl<const FEST: u32> PluginAudioPortsImpl for Haupt<'_, FEST> {
    /// Zwei Eingänge (Haupt-Eingang und Neben-Eingang „Sidechain“), ein Ausgang.
    fn count(&self, is_input: bool) -> u32 {
        if is_input { 2 } else { 1 }
    }

    fn get(&self, index: u32, is_input: bool, writer: &mut AudioPortInfoWriter) {
        match (index, is_input) {
            (0, _) => writer.set(&AudioPortInfo {
                id: ClapId::new(0),
                name: if is_input { b"Eingang" } else { b"Ausgang" },
                channel_count: 2,
                flags: AudioPortFlags::IS_MAIN,
                port_type: Some(AudioPortType::STEREO),
                in_place_pair: None,
            }),
            (1, true) => writer.set(&AudioPortInfo { id: ClapId::new(1), name: b"Sidechain", channel_count: 2, flags: AudioPortFlags::empty(), port_type: Some(AudioPortType::STEREO), in_place_pair: None }),
            _ => {}
        }
    }
}

pub struct Prozessor<'a, const FEST: u32> {
    geteilt: &'a Geteilt,
    host: HostAudioProcessorHandle<'a>,
    rechner: Rechner,
    /// Stand von `Geteilt::folge`, den der Rechner schon übernommen hat
    folge_gesehen: u32,
    /// Latenz, von der der Hauptthread weiß
    latenz: u32,
}

impl<const FEST: u32> Prozessor<'_, FEST> {
    /// Neue Werte vom Hauptthread (Zustand geladen) übernehmen: Gerät mit leerem Zustand.
    fn vom_hauptthread(&mut self) {
        if let Some(w) = self.geteilt.abholen(&mut self.folge_gesehen) {
            self.rechner.alle_setzen(&w);
        }
    }

    /// Ein Parameter-Ereignis vormerken und dem Hauptthread den Wert hinlegen.
    fn parameter(&mut self, id: u32, wert: f64) {
        if FEST == FREI
            && let Some(w) = self.rechner.wert_setzen(id, wert)
        {
            self.geteilt.werte[id as usize - 1].store(w.to_bits(), Ordering::Release);
        }
    }

    /// Hat ein Parameter die Latenz geändert, muss der Hauptthread es dem Host sagen.
    fn latenz_pruefen(&mut self) {
        let l = self.rechner.latenz();
        if l != self.latenz {
            self.latenz = l;
            self.host.request_callback();
        }
    }
}

impl<const FEST: u32> PluginAudioProcessorParams for Prozessor<'_, FEST> {
    fn flush(&mut self, input: &InputEvents, _output: &mut OutputEvents) {
        self.vom_hauptthread();
        for e in input.iter() {
            if let Some(CoreEventSpace::ParamValue(p)) = e.as_core_event()
                && let Some(id) = p.param_id()
            {
                self.parameter(id.get(), p.value());
            }
        }
        self.rechner.uebernehmen();
        self.latenz_pruefen();
    }
}

impl<'a, const FEST: u32> PluginAudioProcessor<'a, Geteilt, Haupt<'a, FEST>> for Prozessor<'a, FEST> {
    fn activate(host: HostAudioProcessorHandle<'a>, _main: &Haupt<'a, FEST>, shared: &'a Geteilt, cfg: PluginAudioConfiguration) -> Result<Self, PluginError> {
        let fs = cfg.sample_rate.round().clamp(1.0, u32::MAX as f64) as u32;
        shared.abtastrate.store(fs, Ordering::Release);
        // `activate` läuft im Hauptthread: Es schreibt gerade niemand, `folge` ist gerade
        let folge_gesehen = shared.folge.load(Ordering::Acquire);
        let rechner = Rechner::neu(fs, shared.lesen());
        let latenz = rechner.latenz();
        Ok(Prozessor { geteilt: shared, host, rechner, folge_gesehen, latenz })
    }

    fn process(&mut self, _process: Process, mut audio: Audio, events: Events) -> Result<ProcessStatus, PluginError> {
        let n = audio.frames_count() as usize;
        self.vom_hauptthread();
        let (ein, aus) = audio.raw_buffers();
        // Rohe Puffer: Kanalzeiger des ersten Ports (32 Bit). Fehlt etwas, bleibt es still.
        let kanal = |b: &clap_sys::audio_buffer::clap_audio_buffer, c: usize| -> Option<*mut f32> {
            if b.data32.is_null() || c >= b.channel_count as usize {
                return None;
            }
            let p = unsafe { *b.data32.add(c) };
            (!p.is_null()).then_some(p)
        };
        let Some(ausgang) = aus.first() else { return Ok(ProcessStatus::Continue) };
        let mut zeiger: [Option<*mut f32>; 2] = [None; 2];
        for (c, z) in zeiger.iter_mut().enumerate() {
            let Some(o) = kanal(ausgang, c) else { continue };
            // Eingang in den Ausgang legen; das Gerät rechnet dann an Ort und Stelle
            match ein.first().and_then(|b| kanal(b, c)) {
                Some(i) if i != o => unsafe { std::ptr::copy(i as *const f32, o, n) },
                Some(_) => {}
                None => unsafe { std::slice::from_raw_parts_mut(o, n) }.fill(0.0),
            }
            *z = Some(o);
        }
        // Neben-Eingang (Sidechain): zweiter Eingangs-Port, wenn der Host ihn füllt
        let mut neben: [Option<*mut f32>; 2] = [None; 2];
        for (c, z) in neben.iter_mut().enumerate() {
            *z = ein.get(1).and_then(|b| kanal(b, c));
        }
        // Stück für Stück zwischen den Parameter-Ereignissen: jedes wirkt ab seinem Sample
        let stueck = |rechner: &mut Rechner, von: usize, bis: usize| {
            for (c, z) in zeiger.iter().enumerate() {
                if let Some(o) = z {
                    let sc = neben[c].map(|p| unsafe { std::slice::from_raw_parts(p.add(von) as *const f32, bis - von) });
                    rechner.kanal_mit(c, unsafe { std::slice::from_raw_parts_mut(o.add(von), bis - von) }, sc);
                }
            }
        };
        let mut pos = 0;
        for e in events.input.iter() {
            let Some(CoreEventSpace::ParamValue(p)) = e.as_core_event() else { continue };
            let Some(id) = p.param_id() else { continue };
            let t = (e.header().time() as usize).min(n);
            if t > pos {
                self.rechner.uebernehmen();
                stueck(&mut self.rechner, pos, t);
                pos = t;
            }
            self.parameter(id.get(), p.value());
        }
        self.rechner.uebernehmen();
        stueck(&mut self.rechner, pos, n);
        self.latenz_pruefen();
        Ok(ProcessStatus::Continue)
    }

    fn reset(&mut self) {
        self.rechner.zuruecksetzen();
    }
}

impl<const FEST: u32> Plugin for PruefPlugin<FEST> {
    type AudioProcessor<'a> = Prozessor<'a, FEST>;
    type Shared<'a> = Geteilt;
    type MainThread<'a> = Haupt<'a, FEST>;

    fn declare_extensions(builder: &mut PluginExtensions<Self>, _shared: Option<&Geteilt>) {
        builder.register::<PluginAudioPorts>().register::<PluginLatency>();
        if FEST == FREI {
            builder.register::<PluginParams>().register::<PluginState>();
        }
    }
}

pub struct Eintrag {
    fabrik: PluginFactoryWrapper<Fabrik>,
}

struct Fabrik {
    beschreibungen: [PluginDescriptor; 5],
}

fn beschreibung_des_plugins(id: &str, name: &str) -> PluginDescriptor {
    PluginDescriptor::new(id, name).with_vendor("OSYNTH Messplatz").with_features([c"audio-effect"])
}

impl Entry for Eintrag {
    fn new(_plugin_path: Option<&CStr>) -> Result<Self, EntryLoadError> {
        Ok(Eintrag {
            fabrik: PluginFactoryWrapper::new(Fabrik {
                beschreibungen: [
                    beschreibung_des_plugins(ID_PRUEFGERAET, "Prüfgerät"),
                    beschreibung_des_plugins(ID_VERZOEGERUNG_1, "Prüfgerät Verzögerung 1"),
                    beschreibung_des_plugins(ID_VERZOEGERUNG_64, "Prüfgerät Verzögerung 64"),
                    beschreibung_des_plugins(ID_VERZOEGERUNG_1000, "Prüfgerät Verzögerung 1000"),
                    beschreibung_des_plugins(ID_VERZOEGERUNG_4097, "Prüfgerät Verzögerung 4097"),
                ],
            }),
        })
    }

    fn declare_factories<'a>(&'a self, builder: &mut EntryFactories<'a>) {
        builder.register_factory(&self.fabrik);
    }
}

fn instanz<'a, const FEST: u32>(host_info: HostInfo<'a>, d: &'a PluginDescriptor) -> PluginInstance<'a> {
    let werte = if FEST == FREI { standardwerte() } else { werte_aus_referenz(&Referenz::Verzoegerung { samples: FEST }).expect("feste Verzögerung liegt im Bereich") };
    PluginInstance::new::<PruefPlugin<FEST>>(host_info, d, move |_| Ok(Geteilt::neu(werte)), |host, geteilt| Ok(Haupt { geteilt, host, latenz_gelesen: Cell::new(None) }))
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
        Some(match i {
            0 => instanz::<FREI>(host_info, d),
            1 => instanz::<1>(host_info, d),
            2 => instanz::<64>(host_info, d),
            3 => instanz::<1000>(host_info, d),
            _ => instanz::<4097>(host_info, d),
        })
    }
}

clack_export_entry!(Eintrag);
