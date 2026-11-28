//! Wer den Kern taktet: JACK (über PipeWire) oder ein Leerlauf-Thread ohne Audio-Gerät.
use crate::gemeinsam::{MAX_BLOCK, MAX_EINGAENGE, MAX_MIDI_EIN, MidiEin};
use crate::kern::Kern;
use assert_no_alloc::assert_no_alloc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub(crate) struct JackProzess {
    pub kern: Kern,
    pub aus_l: jack::Port<jack::AudioOut>,
    pub aus_r: jack::Port<jack::AudioOut>,
    pub ein: Vec<jack::Port<jack::AudioIn>>,
    pub midi: jack::Port<jack::MidiIn>,
    pub midi_puf: Vec<MidiEin>,
}

impl jack::ProcessHandler for JackProzess {
    /// Puffergröße geändert (PipeWire-Quantum): der Kern rechnet jede Größe, nichts zu tun.
    fn buffer_size(&mut self, _: &jack::Client, n: jack::Frames) -> jack::Control {
        self.kern.anzeige.puffer.store(n, Ordering::Relaxed);
        jack::Control::Continue
    }

    fn process(&mut self, _: &jack::Client, ps: &jack::ProcessScope) -> jack::Control {
        rtsan_standalone::realtime_enter();
        assert_no_alloc(|| {
            let n = ps.n_frames() as usize;
            self.midi_puf.clear();
            for m in self.midi.iter(ps) {
                if m.bytes.is_empty() || self.midi_puf.len() == self.midi_puf.capacity() {
                    continue;
                }
                let mut d = [0u8; 3];
                for (i, b) in m.bytes.iter().take(3).enumerate() {
                    d[i] = *b;
                }
                self.midi_puf.push(MidiEin { offset: m.time, daten: d });
            }
            let mut ein: [&[f32]; MAX_EINGAENGE] = [&[]; MAX_EINGAENGE];
            let k = self.ein.len().min(MAX_EINGAENGE);
            for (i, p) in self.ein.iter().take(k).enumerate() {
                ein[i] = p.as_slice(ps);
            }
            let l = self.aus_l.as_mut_slice(ps);
            let r = self.aus_r.as_mut_slice(ps);
            // Größere JACK-Blöcke in Stücken zu höchstens MAX_BLOCK rechnen
            let mut off = 0;
            while off < n {
                let m = (n - off).min(MAX_BLOCK);
                let mut teil: [&[f32]; MAX_EINGAENGE] = [&[]; MAX_EINGAENGE];
                for i in 0..k {
                    teil[i] = &ein[i][off..off + m];
                }
                // MIDI nur im ersten Stück (seltener Fall: Puffer > 4096)
                let midi_teil: &[MidiEin] = if off == 0 { &self.midi_puf } else { &[] };
                self.kern.prozess(m, &teil[..k], midi_teil, &mut l[off..off + m], &mut r[off..off + m]);
                off += m;
            }
        });
        rtsan_standalone::realtime_exit();
        jack::Control::Continue
    }
}

pub(crate) struct JackMeldung {
    pub anzeige: Arc<crate::gemeinsam::Anzeige>,
    /// Abtastrate, mit der die Engine gebaut ist
    pub sr: u32,
}

impl jack::NotificationHandler for JackMeldung {
    fn xrun(&mut self, _: &jack::Client) -> jack::Control {
        self.anzeige.aussetzer.fetch_add(1, Ordering::Relaxed);
        jack::Control::Continue
    }

    unsafe fn shutdown(&mut self, _status: jack::ClientStatus, _reason: &str) {
        self.anzeige.verbunden.store(false, Ordering::Relaxed);
    }

    /// Neue Abtastrate (PipeWire hat umgeschaltet): die Engine muss mit der neuen Rate neu
    /// gebaut werden. Wir melden „nicht verbunden“, der Pflege-Thread verbindet neu.
    fn sample_rate(&mut self, _: &jack::Client, sr: jack::Frames) -> jack::Control {
        if sr != self.sr {
            self.anzeige.verbunden.store(false, Ordering::Relaxed);
        }
        jack::Control::Continue
    }
}

pub(crate) type JackClient = jack::AsyncClient<JackMeldung, JackProzess>;

/// JACK-Client anlegen, Ports registrieren, starten und (je nach Konfig) verbinden.
pub(crate) fn jack_starten(
    konfig: &crate::Konfig,
    baue: impl FnOnce(u32) -> (crate::steuerung::Steuerung, Kern),
) -> Result<(JackClient, crate::steuerung::Steuerung), String> {
    let (client, _) = jack::Client::new(&konfig.client_name, jack::ClientOptions::NO_START_SERVER).map_err(|e| {
        format!("Kein Audio: Die JACK-Schnittstelle von PipeWire ist nicht erreichbar ({e}). OSYNTH läuft ohne Ton weiter.")
    })?;
    let sr = client.sample_rate();
    let (st, kern) = baue(sr);
    let name = |e: jack::Error| format!("JACK: {e}");
    let aus_l = client.register_port("out_L", jack::AudioOut::default()).map_err(name)?;
    let aus_r = client.register_port("out_R", jack::AudioOut::default()).map_err(name)?;
    let mut ein = Vec::new();
    for i in 0..konfig.eingaenge.min(MAX_EINGAENGE as u16) {
        ein.push(client.register_port(&format!("in_{}", i + 1), jack::AudioIn::default()).map_err(name)?);
    }
    let midi = client.register_port("midi_in", jack::MidiIn::default()).map_err(name)?;
    let anzeige = st.anzeige.clone();
    anzeige.verbunden.store(true, Ordering::Relaxed);
    anzeige.puffer.store(client.buffer_size(), Ordering::Relaxed);
    let prozess = JackProzess { kern, aus_l, aus_r, ein, midi, midi_puf: Vec::with_capacity(MAX_MIDI_EIN) };
    let aktiv = client.activate_async(JackMeldung { anzeige, sr }, prozess).map_err(name)?;
    {
        let c = aktiv.as_client();
        let eigen = c.name().to_string();
        if konfig.verbinden {
            let ziele = c.ports(None, Some("32 bit float mono audio"), jack::PortFlags::IS_INPUT | jack::PortFlags::IS_PHYSICAL);
            if ziele.len() >= 2 {
                let _ = c.connect_ports_by_name(&format!("{eigen}:out_L"), &ziele[0]);
                let _ = c.connect_ports_by_name(&format!("{eigen}:out_R"), &ziele[1]);
            }
        }
        if konfig.eingaenge_verbinden {
            let quellen = c.ports(None, Some("32 bit float mono audio"), jack::PortFlags::IS_OUTPUT | jack::PortFlags::IS_PHYSICAL);
            for (i, q) in quellen.iter().take(konfig.eingaenge as usize).enumerate() {
                let _ = c.connect_ports_by_name(q, &format!("{eigen}:in_{}", i + 1));
            }
            let midi = c.ports(None, Some("8 bit raw midi"), jack::PortFlags::IS_OUTPUT | jack::PortFlags::IS_PHYSICAL);
            for q in &midi {
                let _ = c.connect_ports_by_name(q, &format!("{eigen}:midi_in"));
            }
        }
    }
    Ok((aktiv, st))
}

/// Ohne Audio-Gerät: der Kern läuft in Echtzeit-Tempo weiter, der Ton geht verloren.
/// So laufen Transport, Pegel und Plugins auch ohne JACK.
/// Ohne Audio-Gerät: Kern im Echtzeittakt rechnen, Ausgang verwerfen oder (`mitschnitt`)
/// über einen Schreib-Thread als WAV ablegen. Kein Audio-Thread im Sinne von JACK: hier darf
/// reserviert werden, der Kern selbst bleibt unverändert.
pub(crate) fn leerlauf(mut kern: Kern, sr: u32, halt: Arc<AtomicBool>, mitschnitt: Option<std::path::PathBuf>) -> std::thread::JoinHandle<Kern> {
    std::thread::Builder::new()
        .name("osynth-leerlauf".into())
        .spawn(move || {
            let n = 256usize;
            let mut l = vec![0f32; n];
            let mut r = vec![0f32; n];
            let dauer = Duration::from_secs_f64(n as f64 / sr as f64);
            let mut naechst = Instant::now();
            let mut schreiber = mitschnitt.and_then(|p| match mitschnitt_starten(&p, sr) {
                Ok(s) => Some(s),
                Err(e) => {
                    eprintln!("osynth: Mitschnitt {}: {e}", p.display());
                    None
                }
            });
            while !halt.load(Ordering::Relaxed) {
                kern.prozess(n, &[], &[], &mut l, &mut r);
                if let Some((tx, _)) = &schreiber {
                    let mut v = Vec::with_capacity(2 * n);
                    for i in 0..n {
                        v.push(l[i]);
                        v.push(r[i]);
                    }
                    let _ = tx.send(v);
                }
                naechst += dauer;
                let jetzt = Instant::now();
                if naechst > jetzt {
                    std::thread::sleep(naechst - jetzt);
                } else {
                    naechst = jetzt;
                }
            }
            if let Some((tx, t)) = schreiber.take() {
                drop(tx);
                let _ = t.join();
            }
            kern
        })
        .expect("Thread")
}

type Mitschnitt = (std::sync::mpsc::Sender<Vec<f32>>, std::thread::JoinHandle<()>);

fn mitschnitt_starten(pfad: &std::path::Path, sr: u32) -> Result<Mitschnitt, String> {
    let spec = hound::WavSpec { channels: 2, sample_rate: sr, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(pfad, spec).map_err(|e| e.to_string())?;
    let (tx, rx) = std::sync::mpsc::channel::<Vec<f32>>();
    let t = std::thread::Builder::new()
        .name("osynth-mitschnitt".into())
        .spawn(move || {
            for block in rx {
                for x in block {
                    let _ = w.write_sample(x);
                }
            }
            let _ = w.finalize();
        })
        .map_err(|e| e.to_string())?;
    Ok((tx, t))
}

/// Latenz des Audio-Geräts aus JACK: (Audio-Eingang, Ausgang, MIDI-Eingang), Samples.
/// Nicht im Audio-Thread aufrufen.
pub(crate) fn geraet_latenz(c: &JackClient) -> (u32, u32, u32) {
    let c = c.as_client();
    let eigen = c.name().to_string();
    let lat = |port: &str, art: jack::LatencyType| {
        c.port_by_name(&format!("{eigen}:{port}"))
            .and_then(|p| p.get_latency_range(art).ok())
            .map(|(_, max)| max)
            .unwrap_or(0)
    };
    (lat("in_1", jack::LatencyType::Capture), lat("out_L", jack::LatencyType::Playback), lat("midi_in", jack::LatencyType::Capture))
}
