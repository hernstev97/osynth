//! Sampler-Unterstützung in der Engine (OSY-99):
//! 1. [`SamplerCache`]: bereitet Sample-Audio (Mipmaps) und Slices (Flex-Transienten, Raster,
//!    Gleich groß, Manuell) außerhalb des Audio-Threads vor und schiebt sie lockfrei in die
//!    `SamplerBruecke` des jeweiligen eigenen Geräts.
//! 2. [`SamplerSchreiber`]: schreibt im Recorder-Modus 32-Bit-Float-WAV-Dateien aus einem
//!    lockfreien Ring (`rtrb`) außerhalb des Audio-Threads (OSY-74: Eingänge nur aktiv, solange
//!    Aufnahme oder ausdrückliches Mithören läuft).
use crate::samples::{RenderSchluessel, Samples};
use osynth_geraete::sampler::{SamplerAudio, SamplerDaten, slices_berechnen};
use osynth_modell::{AudioClip, EigenGeraet, Projekt, SamplerEinstellung, SamplerModus, SliceArt, StretchModus};
use std::collections::{HashMap, HashSet};
use std::io::BufWriter;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::Duration;

/// Schlüssel für die vorbereiteten Sample-Daten eines Samplers.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct AudioSchluessel {
    render: RenderSchluessel,
}

#[derive(Clone, Debug, PartialEq)]
struct GesendetStand {
    render: Option<RenderSchluessel>,
    slices: Vec<f64>,
    gedehnt: bool,
}

/// Vorbereitete Mipmaps und Transienten-Caches (Steuerung, außerhalb des Audio-Threads).
#[derive(Default)]
pub(crate) struct SamplerCache {
    audio: HashMap<AudioSchluessel, Arc<SamplerAudio>>,
    transienten: HashMap<AudioSchluessel, Vec<(f64, f32)>>,
    gesendet: HashMap<String, GesendetStand>,
}

/// Berechnet den `RenderSchluessel` für einen Sampler (inkl. `Follow Tempo` / `Speed` über
/// `osynth-stretch`, falls aktiv).
pub(crate) fn render_schluessel(sm: &SamplerEinstellung, projekt_tempo: f64, sr: u32) -> Option<(RenderSchluessel, bool)> {
    let sv = sm.sample.as_ref()?;
    let mut clip = AudioClip::neu(sv.clone());
    let mut zeitfaktor = 1.0f64;
    let mut gedehnt = false;
    if sm.folgt_tempo {
        if let Some(qt) = sm.quell_tempo.filter(|t| t.is_finite() && *t > 1.0)
            && projekt_tempo.is_finite()
            && projekt_tempo > 1.0
        {
            zeitfaktor = (qt / projekt_tempo) / sm.speed.faktor();
            gedehnt = (zeitfaktor - 1.0).abs() > 1e-4;
        }
    } else if sm.flex && (sm.speed.faktor() - 1.0).abs() > 1e-4 {
        zeitfaktor = 1.0 / sm.speed.faktor();
        gedehnt = true;
    }
    zeitfaktor = zeitfaktor.clamp(0.125, 8.0);
    clip.modus = if sm.modus == SamplerModus::Slice { StretchModus::Rhythmisch } else { StretchModus::Tonal };
    let k = RenderSchluessel::fest(&clip, zeitfaktor, None, sr);
    Some((k, gedehnt))
}

/// Alle aktuell von Samplern im Projekt benötigten `RenderSchluessel` (für `samples_aufraeumen`).
pub(crate) fn alle_schluessel(p: &Projekt, sr: u32) -> Vec<RenderSchluessel> {
    let tempo = if p.tempo.is_finite() && p.tempo > 1.0 { p.tempo } else { 120.0 };
    crate::graph::aktive_plugins(p)
        .filter_map(|(_, g)| match &g.eigen {
            Some(EigenGeraet::Sampler(sm)) => render_schluessel(sm, tempo, sr).map(|(k, _)| k),
            _ => None,
        })
        .collect()
}

impl SamplerCache {
    /// Gleicht alle aktiven Sampler im Projekt mit `samples` ab und schiebt fertige
    /// `SamplerDaten` (Mipmaps + Slices) lockfrei an die Instanzen im Audio-Thread.
    pub fn abgleichen(&mut self, p: &Projekt, sr: u32, samples: &mut Samples, eigene: &crate::eigen::EigeneGeraete) {
        let tempo = if p.tempo.is_finite() && p.tempo > 1.0 { p.tempo } else { 120.0 };
        let mut aktive_ids: HashSet<String> = HashSet::new();
        let mut aktive_keys: HashSet<AudioSchluessel> = HashSet::new();

        for (_, g) in crate::graph::aktive_plugins(p) {
            let Some(EigenGeraet::Sampler(sm)) = &g.eigen else { continue };
            let Some(pl) = eigene.platz(&g.id) else { continue };
            let Some(bruecke) = &pl.geteilt.sampler_bruecke else { continue };
            aktive_ids.insert(g.id.clone());

            let Some((rk, gedehnt)) = render_schluessel(sm, tempo, sr) else {
                // Kein Sample geladen -> falls vorher eines da war, entladen
                let leer = GesendetStand { render: None, slices: Vec::new(), gedehnt: false };
                if self.gesendet.get(&g.id) != Some(&leer) {
                    bruecke.setzen(None);
                    self.gesendet.insert(g.id.clone(), leer);
                }
                continue;
            };

            let ak = AudioSchluessel { render: rk.clone() };
            aktive_keys.insert(ak.clone());

            // Dekodieren / Dehnen anstoßen oder aus Cache holen
            let Some(gerendert) = samples.holen(&rk) else {
                continue;
            };

            // Mipmap-Audio einmal je Schlüssel bauen
            let audio = self
                .audio
                .entry(ak.clone())
                .or_insert_with(|| Arc::new(SamplerAudio::neu(&gerendert.l, &gerendert.r, sr)))
                .clone();

            // Transienten bei Bedarf einmal je Schlüssel über `osynth-stretch` (Flex) erkennen
            let transienten = if sm.modus == SamplerModus::Slice && sm.slice_art == SliceArt::Transienten {
                self.transienten
                    .entry(ak.clone())
                    .or_insert_with(|| transienten_erkennen(&gerendert.l, &gerendert.r, sr))
                    .as_slice()
            } else {
                &[]
            };

            let dauer_s = audio.frames as f64 / sr.max(1) as f64;
            let slice_bpm = if sm.folgt_tempo { tempo } else { sm.quell_tempo.unwrap_or(tempo) };
            let slices = slices_berechnen(
                sm.slice_art,
                sm.start,
                sm.ende,
                dauer_s,
                slice_bpm,
                sm.slice_empfindlichkeit,
                sm.slice_raster,
                sm.slice_anzahl,
                transienten,
                &sm.slices,
            );

            let stand = GesendetStand { render: Some(rk), slices: slices.clone(), gedehnt };
            if self.gesendet.get(&g.id) != Some(&stand) {
                bruecke.setzen(Some(SamplerDaten { audio, slices: slices.into_boxed_slice(), gedehnt }));
                self.gesendet.insert(g.id.clone(), stand);
            }
        }

        self.gesendet.retain(|id, _| aktive_ids.contains(id));
        if self.audio.len() > aktive_keys.len() + 8 {
            self.audio.retain(|k, _| aktive_keys.contains(k));
            self.transienten.retain(|k, _| aktive_keys.contains(k));
        }
    }
}

/// Flex-Transientenerkennung aus `osynth-stretch` (OSY-55), normiert auf 0…1.
fn transienten_erkennen(l: &[f32], r: &[f32], sr: u32) -> Vec<(f64, f32)> {
    let n = l.len().max(r.len());
    if n < 1024 {
        return Vec::new();
    }
    #[cfg(feature = "stretch")]
    {
        let stereo = [l.to_vec(), r.to_vec()];
        osynth_stretch::transienten(&stereo, sr)
            .into_iter()
            .map(|t| (t.frame as f64 / n as f64, t.staerke))
            .collect()
    }
    #[cfg(not(feature = "stretch"))]
    {
        let _ = sr;
        Vec::new()
    }
}

// ---------------------------------------------------------------------------
// Recorder-Modus: WAV-Schreiber im Hintergrund (OSY-74 & OSY-77)
// ---------------------------------------------------------------------------

pub(crate) enum SamplerSchreibBefehl {
    Start { plugin_id: String, ordner: PathBuf, kanaele: u16 },
    Stop { frames: u64 },
    Abbrechen,
}

#[derive(Debug)]
pub(crate) struct SamplerAufnahmeFertig {
    pub plugin_id: String,
    pub datei: PathBuf,
}

pub(crate) struct SamplerSchreiber {
    tx: Option<mpsc::Sender<SamplerSchreibBefehl>>,
    pub fertig: mpsc::Receiver<Result<SamplerAufnahmeFertig, String>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

struct LaufenderTake {
    plugin_id: String,
    pfad: PathBuf,
    writer: hound::WavWriter<BufWriter<std::fs::File>>,
    kanaele: usize,
    geschrieben: u64,
    ziel_frames: Option<u64>,
}

impl SamplerSchreiber {
    pub fn neu(mut daten: rtrb::Consumer<f32>, rate: u32) -> Self {
        let (tx, rx) = mpsc::channel::<SamplerSchreibBefehl>();
        let (ftx, frx) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("osynth-sampler-rec".into())
            .spawn(move || {
                let mut take: Option<LaufenderTake> = None;
                let mut nummer = 0u32;
                let mut offen = true;
                let schliessen = |t: LaufenderTake, ftx: &mpsc::Sender<Result<SamplerAufnahmeFertig, String>>| {
                    if t.geschrieben == 0 {
                        drop(t.writer);
                        let _ = std::fs::remove_file(&t.pfad);
                        return;
                    }
                    match t.writer.finalize() {
                        Ok(()) => {
                            let _ = ftx.send(Ok(SamplerAufnahmeFertig { plugin_id: t.plugin_id, datei: t.pfad }));
                        }
                        Err(e) => {
                            let _ = ftx.send(Err(format!("Sampler-Aufnahme {}: {e}", t.pfad.display())));
                        }
                    }
                };
                loop {
                    let b = match rx.recv_timeout(Duration::from_millis(5)) {
                        Ok(b) => Some(b),
                        Err(mpsc::RecvTimeoutError::Timeout) => None,
                        Err(mpsc::RecvTimeoutError::Disconnected) => {
                            offen = false;
                            None
                        }
                    };
                    let mut befehle = Vec::new();
                    if let Some(b) = b {
                        befehle.push(b);
                    }
                    while let Ok(b) = rx.try_recv() {
                        befehle.push(b);
                    }
                    for b in befehle {
                        match b {
                            SamplerSchreibBefehl::Start { plugin_id, ordner, kanaele } => {
                                if let Some(alt) = take.take() {
                                    schliessen(alt, &ftx);
                                }
                                // Alte Reste aus dem Ring verwerfen
                                while daten.pop().is_ok() {}
                                nummer += 1;
                                let _ = std::fs::create_dir_all(&ordner);
                                let zeit = std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)
                                    .map(|d| d.as_secs())
                                    .unwrap_or(0);
                                let basis = format!("Sampler-{zeit}-{nummer}");
                                let mut pfad = ordner.join(format!("{basis}.wav"));
                                let mut zusatz = 1u32;
                                let datei = loop {
                                    match std::fs::OpenOptions::new().write(true).create_new(true).open(&pfad) {
                                        Ok(f) => break Ok(f),
                                        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && zusatz < 10_000 => {
                                            zusatz += 1;
                                            pfad = ordner.join(format!("{basis}-{zusatz}.wav"));
                                        }
                                        Err(e) => break Err(e),
                                    }
                                };
                                let ch = kanaele.clamp(1, 2);
                                let spec = hound::WavSpec {
                                    channels: ch,
                                    sample_rate: rate,
                                    bits_per_sample: 32,
                                    sample_format: hound::SampleFormat::Float,
                                };
                                match datei.map_err(hound::Error::from).and_then(|f| hound::WavWriter::new(BufWriter::new(f), spec)) {
                                    Ok(writer) => {
                                        take = Some(LaufenderTake {
                                            plugin_id,
                                            pfad,
                                            writer,
                                            kanaele: ch as usize,
                                            geschrieben: 0,
                                            ziel_frames: None,
                                        });
                                    }
                                    Err(e) => {
                                        let _ = ftx.send(Err(format!("Sampler-Aufnahme {}: {e}", pfad.display())));
                                    }
                                }
                            }
                            SamplerSchreibBefehl::Stop { frames } => {
                                if let Some(t) = take.as_mut() {
                                    t.ziel_frames = Some(frames);
                                }
                            }
                            SamplerSchreibBefehl::Abbrechen => {
                                if let Some(t) = take.take() {
                                    drop(t.writer);
                                    let _ = std::fs::remove_file(&t.pfad);
                                }
                                while daten.pop().is_ok() {}
                            }
                        }
                    }
                    if let Some(t) = take.as_mut() {
                        let k = t.kanaele.max(1);
                        let bis = t.ziel_frames.unwrap_or(u64::MAX);
                        while t.geschrieben < bis && daten.slots() >= k {
                            for _ in 0..k {
                                let s = daten.pop().unwrap_or(0.0);
                                let _ = t.writer.write_sample(s);
                            }
                            t.geschrieben += 1;
                        }
                        if t.ziel_frames.is_some_and(|z| t.geschrieben >= z || daten.slots() < k) {
                            let fert = take.take().unwrap();
                            schliessen(fert, &ftx);
                        }
                    }
                    if !offen {
                        if let Some(mut t) = take.take() {
                            let k = t.kanaele.max(1);
                            while daten.slots() >= k {
                                for _ in 0..k {
                                    let _ = t.writer.write_sample(daten.pop().unwrap_or(0.0));
                                }
                                t.geschrieben += 1;
                            }
                            schliessen(t, &ftx);
                        }
                        return;
                    }
                }
            })
            .expect("Thread");
        SamplerSchreiber { tx: Some(tx), fertig: frx, thread: Some(thread) }
    }

    pub fn senden(&self, b: SamplerSchreibBefehl) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(b);
        }
    }
}

impl Drop for SamplerSchreiber {
    fn drop(&mut self) {
        self.tx = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
