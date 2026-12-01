//! Wer den Kern taktet: JACK (über PipeWire) oder ein Leerlauf-Thread ohne Audio-Gerät.
use crate::gemeinsam::{MAX_BLOCK, MAX_EINGAENGE, MAX_MIDI_EIN, MIDI_QUELLEN, MidiEin};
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
    /// je MIDI-Quelle ein Port (`midi_in_1` …), Index = `MidiEin::quelle`
    pub midi: Vec<jack::Port<jack::MidiIn>>,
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
            let mut quellen = 0;
            for (q, port) in self.midi.iter().enumerate() {
                let vorher = self.midi_puf.len();
                for m in port.iter(ps) {
                    if m.bytes.is_empty() || self.midi_puf.len() == self.midi_puf.capacity() {
                        continue;
                    }
                    let mut d = [0u8; 3];
                    for (i, b) in m.bytes.iter().take(3).enumerate() {
                        d[i] = *b;
                    }
                    self.midi_puf.push(MidiEin { offset: m.time, daten: d, quelle: q as u8 });
                }
                quellen += (self.midi_puf.len() > vorher) as usize;
            }
            if quellen > 1 {
                // mehrere Quellen im selben Block: nach Zeit ordnen, stabil und ohne Reservierung
                einfuegend_sortieren(&mut self.midi_puf);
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

/// Stabil nach `offset` sortieren, ohne zu reservieren (wenige Ereignisse je Block).
pub(crate) fn einfuegend_sortieren(v: &mut [MidiEin]) {
    for i in 1..v.len() {
        let mut j = i;
        while j > 0 && v[j - 1].offset > v[j].offset {
            v.swap(j - 1, j);
            j -= 1;
        }
    }
}

const AUDIO: &str = "32 bit float mono audio";
const MIDI: &str = "8 bit raw midi";

/// Physische Ports eines Typs in JACK-Reihenfolge (Aufnahme: `IS_OUTPUT`, Wiedergabe:
/// `IS_INPUT`).
fn physisch(c: &jack::Client, typ: &str, richtung: jack::PortFlags) -> Vec<String> {
    c.ports(None, Some(typ), richtung | jack::PortFlags::IS_PHYSICAL)
}

/// Wie viele Audio-Eingänge (`in_1` …) OSYNTH anlegt: so viele, wie es Aufnahme-Eingänge gibt,
/// mindestens `konfig.eingaenge`, höchstens 16.
fn anzahl_eingaenge(konfig: &crate::Konfig, physische: usize) -> usize {
    let min = (konfig.eingaenge as usize).min(MAX_EINGAENGE);
    if konfig.eingaenge_verbinden { physische.clamp(min, MAX_EINGAENGE) } else { min }
}

/// JACK-Client anlegen, Ports registrieren, starten und verbinden ([`verkabeln`]).
/// `baue(abtastrate, eingänge)` legt Steuerung und Kern an.
pub(crate) fn jack_starten(
    konfig: &crate::Konfig,
    verkabelung: &crate::Verkabelung,
    baue: impl FnOnce(u32, usize) -> (crate::steuerung::Steuerung, Kern),
) -> Result<(JackClient, crate::steuerung::Steuerung, Verkabelt), String> {
    let (client, _) = jack::Client::new(&konfig.client_name, jack::ClientOptions::NO_START_SERVER).map_err(|e| {
        format!("Kein Audio: Die JACK-Schnittstelle von PipeWire ist nicht erreichbar ({e}). OSYNTH läuft ohne Ton weiter.")
    })?;
    let sr = client.sample_rate();
    let n_ein = anzahl_eingaenge(konfig, physisch(&client, AUDIO, jack::PortFlags::IS_OUTPUT).len());
    let (mut st, kern) = baue(sr, n_ein);
    let name = |e: jack::Error| format!("JACK: {e}");
    let aus_l = client.register_port("out_L", jack::AudioOut::default()).map_err(name)?;
    let aus_r = client.register_port("out_R", jack::AudioOut::default()).map_err(name)?;
    let mut ein = Vec::new();
    for i in 0..n_ein {
        ein.push(client.register_port(&format!("in_{}", i + 1), jack::AudioIn::default()).map_err(name)?);
    }
    let mut midi = Vec::new();
    for q in 0..MIDI_QUELLEN {
        midi.push(client.register_port(&format!("midi_in_{}", q + 1), jack::MidiIn::default()).map_err(name)?);
    }
    let anzeige = st.anzeige.clone();
    anzeige.verbunden.store(true, Ordering::Relaxed);
    anzeige.puffer.store(client.buffer_size(), Ordering::Relaxed);
    let prozess = JackProzess { kern, aus_l, aus_r, ein, midi, midi_puf: Vec::with_capacity(MAX_MIDI_EIN) };
    let aktiv = client.activate_async(JackMeldung { anzeige, sr }, prozess).map_err(name)?;
    let mut verkabelt = Verkabelt { n_ein, ..Default::default() };
    // noch kein Projekt: kein Eingang gebraucht, also bleibt jedes Aufnahmegerät zu
    verkabeln(aktiv.as_client(), konfig, verkabelung, &mut verkabelt, 0, true);
    st.midi_vorhanden_setzen(verkabelt.gesehen.2.clone());
    st.midi_quellen_setzen(verkabelt.midi.clone());
    st.eingangsgeraet_setzen(verkabelt.erstes_geraet());
    Ok((aktiv, st, verkabelt))
}

/// Stand der Verkabelung mit den Geräten (außerhalb des Audio-Threads).
#[derive(Clone, Debug, Default)]
pub(crate) struct Verkabelt {
    /// Anzahl der Ports `in_1` …
    pub n_ein: usize,
    /// Geräte-Port je OSYNTH-Eingang (Index = `Eingang::Audio::erster`): die Zuordnung, auch
    /// wenn der Eingang gerade nicht verbunden ist
    pub ein: Vec<String>,
    /// Eingänge, die verbunden sind, weil eine Spur sie braucht (Bit i = Eingang i+1)
    pub gebraucht: u32,
    /// Geräte-Port je MIDI-Quelle (`midi_in_<q+1>`)
    pub midi: Vec<Option<String>>,
    /// Ausgang links/rechts
    pub aus: Option<[String; 2]>,
    /// Physische Ports beim letzten Abgleich (Aufnahme, Wiedergabe, MIDI): ändert sich das,
    /// wird neu verkabelt (Gerät eingesteckt oder abgezogen)
    pub gesehen: (Vec<String>, Vec<String>, Vec<String>),
}

impl Verkabelt {
    /// Wie viele Eingänge das erste Eingangsgerät hat (so viele Einträge von `ein` gehören
    /// zum selben Gerät wie „Eingang 1“). Ohne Eingänge: keine Grenze.
    pub fn erstes_geraet(&self) -> usize {
        match self.ein.first() {
            Some(e) => self.ein.iter().take_while(|p| geraet_von(p) == geraet_von(e)).count(),
            None => usize::MAX,
        }
    }
}

/// Gerät (JACK-Client) eines Ports: Teil vor dem ersten Doppelpunkt.
pub(crate) fn geraet_von(port: &str) -> &str {
    port.split_once(':').map(|(g, _)| g).unwrap_or(port)
}

/// Lesbarer Name eines Geräte-Ports. PipeWire meldet Audio als
/// „Komplete Audio 6 MK2 Analog Stereo Input 1/2:capture_FL“ und MIDI als
/// „Midi-Bridge:Komplete Audio 6 MK2: MIDI 1 (capture)“.
pub(crate) fn port_lesbar(name: &str) -> crate::GeraetePort {
    let (geraet, rest) = name.split_once(':').unwrap_or(("", name));
    if geraet == "Midi-Bridge" {
        // „Komplete Audio 6 MK2: MIDI 1 (capture)“ → Gerät „Komplete Audio 6 MK2“, Kanal „MIDI 1“
        let ohne = rest.trim_end_matches(" (capture)").trim_end_matches(" (playback)").trim();
        let (g, k) = ohne.split_once(": ").or_else(|| ohne.split_once(':')).unwrap_or((ohne, ""));
        return crate::GeraetePort { name: name.into(), geraet: g.trim().into(), kanal: k.trim().into() };
    }
    let kanal = rest
        .trim_start_matches("capture_")
        .trim_start_matches("playback_")
        .trim_start_matches("monitor_")
        .to_string();
    crate::GeraetePort { name: name.into(), geraet: geraet.into(), kanal }
}

/// Wörter, die zwei Gerätenamen am Anfang gemeinsam haben.
fn gemeinsame_woerter(a: &str, b: &str) -> usize {
    a.split_whitespace().zip(b.split_whitespace()).take_while(|(x, y)| x == y).count()
}

/// Reihenfolge der OSYNTH-Eingänge: erst das Eingangsgerät (Einstellung, sonst das Gerät, das
/// dem Ausgangsgerät am ähnlichsten heißt, wie Logic „Eingang = Ausgang“), dann die übrigen in
/// JACK-Reihenfolge. So ist „Eingang 1–2“ beim Audio-Interface auch Eingang 1–2 am Gerät.
pub(crate) fn eingang_ordnung(aufnahme: &[String], ausgang_geraet: Option<&str>, wahl: Option<&str>) -> Vec<String> {
    let geraete: Vec<&str> = {
        let mut g: Vec<&str> = Vec::new();
        for p in aufnahme {
            let x = geraet_von(p);
            if !g.contains(&x) {
                g.push(x);
            }
        }
        g
    };
    let erstes = wahl
        .filter(|w| geraete.contains(w))
        .or_else(|| {
            let aus = ausgang_geraet?;
            geraete.iter().copied().map(|g| (gemeinsame_woerter(g, aus), g)).filter(|(n, _)| *n > 0).max_by_key(|(n, _)| *n).map(|(_, g)| g)
        });
    let mut v: Vec<String> = aufnahme.iter().filter(|p| Some(geraet_von(p)) == erstes).cloned().collect();
    v.extend(aufnahme.iter().filter(|p| Some(geraet_von(p)) != erstes).cloned());
    v
}

/// MIDI-Quellen auf die Ports `midi_in_<q+1>` verteilen: Vorhandene behalten ihren Platz,
/// neue nehmen den ersten freien, abgezogene oder abgeschaltete geben ihn frei.
pub(crate) fn midi_plaetze(plaetze: &mut Vec<Option<String>>, quellen: &[String], aus: &[String]) {
    plaetze.resize(MIDI_QUELLEN, None);
    for p in plaetze.iter_mut() {
        if p.as_ref().is_some_and(|n| !quellen.contains(n) || aus.contains(n)) {
            *p = None;
        }
    }
    for q in quellen.iter().filter(|q| !aus.contains(q)) {
        if plaetze.iter().any(|p| p.as_ref() == Some(q)) {
            continue;
        }
        if let Some(frei) = plaetze.iter_mut().find(|p| p.is_none()) {
            *frei = Some(q.clone());
        }
    }
}

/// Port `eigen:port` genau mit `ziel` verbinden (oder mit nichts): fremde Verbindungen weg.
/// `eingang` = OSYNTH-Port nimmt auf (Verbindung Gerät → OSYNTH).
fn genau(c: &jack::Client, eigen: &str, ziel: Option<&str>, eingang: bool) {
    let voll = format!("{}:{eigen}", c.name());
    let Some(p) = c.port_by_name(&voll) else { return };
    let jetzt = p.get_connections().unwrap_or_default();
    for x in &jetzt {
        if Some(x.as_str()) != ziel {
            let _ = if eingang { c.disconnect_ports_by_name(x, &voll) } else { c.disconnect_ports_by_name(&voll, x) };
        }
    }
    if let Some(z) = ziel
        && !jetzt.iter().any(|x| x == z)
    {
        let _ = if eingang { c.connect_ports_by_name(z, &voll) } else { c.connect_ports_by_name(&voll, z) };
    }
}

/// Womit die Ports `in_1` … verbunden werden: mit ihrem Geräte-Port aus `ordnung`, aber nur,
/// wenn eine Spur den Eingang braucht (`gebraucht`, Bit i = Eingang i+1). Ein verbundener
/// Eingang hält bei PipeWire das Aufnahmegerät offen und zieht es in den Takt der Wiedergabe.
/// OSYNTH öffnet deshalb kein Aufnahmegerät, nur weil es läuft (wie Logic, das nur das eine
/// gewählte Eingangsgerät anfasst): Ein Funk-Headset (HyperX Cloud III Wireless) stürzte ab,
/// sobald sein Mikrofon und die Eingänge der anderen Karten mit der Wiedergabe mitliefen.
pub(crate) fn eingang_ziele(ordnung: &[String], n_ein: usize, gebraucht: u32) -> Vec<Option<&str>> {
    (0..n_ein).map(|i| ordnung.get(i).filter(|_| i < 32 && gebraucht >> i & 1 == 1).map(String::as_str)).collect()
}

/// Mit den Geräten verkabeln: Ausgang (Einstellung oder die ersten beiden Wiedergabe-Ports),
/// Eingänge in [`eingang_ordnung`], soweit `gebraucht` ([`eingang_ziele`]), MIDI-Quellen nach
/// [`midi_plaetze`]. Ausgang und MIDI nur, wenn `immer` oder sich Geräte oder Einstellung
/// geändert haben (sonst blieben Verbindungen, die jemand von Hand in qpwgraph gezogen hat,
/// nicht stehen); die Audio-Eingänge auch, wenn sich `gebraucht` geändert hat. Gibt `true`
/// zurück, wenn neu verkabelt wurde.
pub(crate) fn verkabeln(c: &jack::Client, konfig: &crate::Konfig, v: &crate::Verkabelung, stand: &mut Verkabelt, gebraucht: u32, immer: bool) -> bool {
    let aufnahme = physisch(c, AUDIO, jack::PortFlags::IS_OUTPUT);
    let wiedergabe = physisch(c, AUDIO, jack::PortFlags::IS_INPUT);
    let midi = physisch(c, MIDI, jack::PortFlags::IS_OUTPUT);
    let gesehen = (aufnahme.clone(), wiedergabe.clone(), midi.clone());
    let geraete_neu = immer || gesehen != stand.gesehen;
    if !geraete_neu && gebraucht == stand.gebraucht {
        return false;
    }
    stand.gesehen = gesehen;
    stand.gebraucht = gebraucht;
    // Ausgang
    let aus = v
        .ausgang
        .clone()
        .filter(|[l, r]| wiedergabe.contains(l) && wiedergabe.contains(r))
        .or_else(|| (wiedergabe.len() >= 2).then(|| [wiedergabe[0].clone(), wiedergabe[1].clone()]));
    if konfig.verbinden && geraete_neu {
        genau(c, "out_L", aus.as_ref().map(|a| a[0].as_str()), false);
        genau(c, "out_R", aus.as_ref().map(|a| a[1].as_str()), false);
        stand.aus = aus.clone();
    }
    // Eingänge und MIDI
    let ordnung = eingang_ordnung(&aufnahme, aus.as_ref().map(|a| geraet_von(&a[0])), v.eingangsgeraet.as_deref());
    if konfig.eingaenge_verbinden {
        for (i, ziel) in eingang_ziele(&ordnung, stand.n_ein, gebraucht).into_iter().enumerate() {
            genau(c, &format!("in_{}", i + 1), ziel, true);
        }
        stand.ein = ordnung.into_iter().take(stand.n_ein).collect();
        if geraete_neu {
            midi_plaetze(&mut stand.midi, &midi, &v.midi_aus);
            for q in 0..MIDI_QUELLEN {
                genau(c, &format!("midi_in_{}", q + 1), stand.midi[q].as_deref(), true);
            }
        }
    }
    true
}

/// Was der Audio-Server anbietet und wie OSYNTH verkabelt ist (für die Einstellungen).
pub(crate) fn geraete(c: &jack::Client, stand: &Verkabelt, v: &crate::Verkabelung) -> crate::Geraete {
    let midi = physisch(c, MIDI, jack::PortFlags::IS_OUTPUT);
    crate::Geraete {
        verbunden: true,
        audio_ein: stand.ein.iter().map(|p| port_lesbar(p)).collect(),
        audio_aus: physisch(c, AUDIO, jack::PortFlags::IS_INPUT).iter().map(|p| port_lesbar(p)).collect(),
        ausgang: stand.aus.clone(),
        midi_ein: midi.iter().map(|p| (port_lesbar(p), !v.midi_aus.contains(p))).collect(),
        abtastrate: c.sample_rate() as u32,
        puffer: c.buffer_size(),
    }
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
/// Audio-Eingang: der größte Wert der verbundenen Eingänge (`gebraucht`), ohne verbundenen
/// Eingang der von `in_1`. Nicht im Audio-Thread aufrufen.
pub(crate) fn geraet_latenz(c: &JackClient, gebraucht: u32) -> (u32, u32, u32) {
    let c = c.as_client();
    let eigen = c.name().to_string();
    let lat = |port: &str, art: jack::LatencyType| {
        c.port_by_name(&format!("{eigen}:{port}"))
            .and_then(|p| p.get_latency_range(art).ok())
            .map(|(_, max)| max)
            .unwrap_or(0)
    };
    let ein = (0..MAX_EINGAENGE)
        .filter(|i| gebraucht >> i & 1 == 1)
        .map(|i| lat(&format!("in_{}", i + 1), jack::LatencyType::Capture))
        .max()
        .unwrap_or_else(|| lat("in_1", jack::LatencyType::Capture));
    (ein, lat("out_L", jack::LatencyType::Playback), lat("midi_in_1", jack::LatencyType::Capture))
}
