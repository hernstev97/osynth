//! Aufnahme: Audio aus dem Ring des Audio-Threads in WAV-Dateien (32 Bit float) schreiben.
//!
//! Der Kern schiebt nur während einer laufenden Aufnahme die Eingänge (verschränkt) in den
//! Ring und meldet Anfang und Ende jedes Durchgangs mit dem Frame-Zähler. Dieser Thread
//! schreibt je aufnahmebereiter Audiospur eine Datei pro Durchgang (Cycle: ein Take je Runde).
use std::collections::VecDeque;
use std::io::BufWriter;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

#[derive(Clone, Debug)]
pub(crate) struct AufnahmeSpur {
    pub id: String,
    pub name: String,
    /// Eingangskanäle (0-basiert), 1 = mono, 2 = stereo
    pub kanaele: Vec<usize>,
}

pub(crate) enum SchreibBefehl {
    Sitzung { spuren: Vec<AufnahmeSpur>, ordner: PathBuf },
    /// `ueberspringen`: so viele Frames am Anfang weglassen (Aufnahme läge sonst vor Schlag 0)
    Start { frame: u64, schlag: f64, ueberspringen: u64 },
    Stop { frame: u64 },
}

#[derive(Debug)]
pub(crate) struct Fertig {
    pub spur_id: String,
    pub datei: PathBuf,
    pub position: f64,
}

pub(crate) struct Schreiber {
    tx: Option<mpsc::Sender<SchreibBefehl>>,
    pub fertig: mpsc::Receiver<Result<Fertig, String>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

struct Take {
    stop: Option<u64>,
    ueberspringen: u64,
    schlag: f64,
    dateien: Vec<(String, PathBuf, hound::WavWriter<BufWriter<std::fs::File>>, Vec<usize>)>,
}

fn dateiname(name: &str) -> String {
    let n: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    if n.is_empty() { "Spur".into() } else { n }
}

impl Schreiber {
    pub fn neu(mut daten: rtrb::Consumer<f32>, n_ein: usize, rate: u32) -> Schreiber {
        let (tx, rx) = mpsc::channel::<SchreibBefehl>();
        let (ftx, frx) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("osynth-aufnahme".into())
            .spawn(move || {
                let mut spuren: Vec<AufnahmeSpur> = Vec::new();
                let mut ordner = std::env::temp_dir();
                let mut take: Option<Take> = None;
                let mut verbraucht: u64 = 0;
                let mut befehle: VecDeque<SchreibBefehl> = VecDeque::new();
                let mut nummer = 0u32;
                let mut offen = true;
                let mut frame = vec![0f32; n_ein.max(1)];
                let schliessen = |t: Take, ftx: &mpsc::Sender<Result<Fertig, String>>| {
                    for (id, pfad, w, _) in t.dateien {
                        match w.finalize() {
                            Ok(()) => {
                                let _ = ftx.send(Ok(Fertig { spur_id: id, datei: pfad, position: t.schlag }));
                            }
                            Err(e) => {
                                let _ = ftx.send(Err(format!("Aufnahme {}: {e}", pfad.display())));
                            }
                        }
                    }
                };
                loop {
                    match rx.recv_timeout(Duration::from_millis(5)) {
                        Ok(b) => befehle.push_back(b),
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => offen = false,
                    }
                    while let Ok(b) = rx.try_recv() {
                        befehle.push_back(b);
                    }
                    // Daten des offenen Takes schreiben
                    if let Some(t) = take.as_mut() {
                        let bis = t.stop.unwrap_or(u64::MAX);
                        while verbraucht < bis && n_ein > 0 && daten.slots() >= n_ein {
                            for x in frame.iter_mut() {
                                *x = daten.pop().unwrap_or(0.0);
                            }
                            if t.ueberspringen > 0 {
                                t.ueberspringen -= 1;
                            } else {
                                for (_, _, w, k) in t.dateien.iter_mut() {
                                    for &c in k.iter() {
                                        let _ = w.write_sample(frame.get(c).copied().unwrap_or(0.0));
                                    }
                                }
                            }
                            verbraucht += 1;
                        }
                        if t.stop.is_some_and(|s| verbraucht >= s) {
                            schliessen(take.take().unwrap(), &ftx);
                        }
                    }
                    // Befehle der Reihe nach, ein Start erst, wenn der vorige Take fertig ist
                    while let Some(b) = befehle.front() {
                        let warten = matches!(b, SchreibBefehl::Start { .. })
                            && take.as_ref().is_some_and(|t| t.stop.is_some_and(|s| verbraucht < s));
                        if warten {
                            break;
                        }
                        match befehle.pop_front().unwrap() {
                            SchreibBefehl::Sitzung { spuren: s, ordner: o } => {
                                spuren = s;
                                ordner = o;
                            }
                            SchreibBefehl::Start { frame: f, schlag, ueberspringen } => {
                                if let Some(t) = take.take() {
                                    schliessen(t, &ftx);
                                }
                                verbraucht = verbraucht.max(f);
                                nummer += 1;
                                let _ = std::fs::create_dir_all(&ordner);
                                let zeit = std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)
                                    .map(|d| d.as_secs())
                                    .unwrap_or(0);
                                let mut dateien = Vec::new();
                                for (idx, s) in spuren.iter().enumerate() {
                                    // K4: Spur-Index im Namen + exklusives Anlegen (`create_new`),
                                    // damit gleichnamige Spuren oder zwei Takes in derselben
                                    // Sekunde niemals dieselbe Datei überschreiben.
                                    let basis = format!("{}-{}-{zeit}-{nummer}", dateiname(&s.name), idx + 1);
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
                                    let spec = hound::WavSpec {
                                        channels: s.kanaele.len().max(1) as u16,
                                        sample_rate: rate,
                                        bits_per_sample: 32,
                                        sample_format: hound::SampleFormat::Float,
                                    };
                                    match datei
                                        .map_err(hound::Error::from)
                                        .and_then(|f| hound::WavWriter::new(BufWriter::new(f), spec))
                                    {
                                        Ok(w) => dateien.push((s.id.clone(), pfad, w, s.kanaele.clone())),
                                        Err(e) => {
                                            let _ = ftx.send(Err(format!("Aufnahme {}: {e}", pfad.display())));
                                        }
                                    }
                                }
                                take = Some(Take { stop: None, ueberspringen, schlag, dateien });
                            }
                            SchreibBefehl::Stop { frame: f } => {
                                if let Some(t) = take.as_mut() {
                                    t.stop = Some(f);
                                }
                            }
                        }
                    }
                    if !offen && befehle.is_empty() {
                        if let Some(mut t) = take.take() {
                            // restliche Daten noch schreiben (wie im Hauptloop: `ueberspringen` beachten)
                            while n_ein > 0 && daten.slots() >= n_ein && t.stop.is_none_or(|s| verbraucht < s) {
                                for x in frame.iter_mut() {
                                    *x = daten.pop().unwrap_or(0.0);
                                }
                                if t.ueberspringen > 0 {
                                    t.ueberspringen -= 1;
                                } else {
                                    for (_, _, w, k) in t.dateien.iter_mut() {
                                        for &c in k.iter() {
                                            let _ = w.write_sample(frame.get(c).copied().unwrap_or(0.0));
                                        }
                                    }
                                }
                                verbraucht += 1;
                            }
                            t.stop = Some(verbraucht);
                            schliessen(t, &ftx);
                        }
                        return;
                    }
                }
            })
            .expect("Thread");
        Schreiber { tx: Some(tx), fertig: frx, thread: Some(thread) }
    }

    pub fn senden(&self, b: SchreibBefehl) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(b);
        }
    }
}

impl Drop for Schreiber {
    fn drop(&mut self) {
        self.tx = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
