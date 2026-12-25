//! Wellenform-Übersichten: im Hintergrund aus der Datei berechnet (Min/Max in Stufen),
//! beim Zeichnen nur noch nachgeschlagen, nie aus den Rohdaten pro Bild.
use osynth_modell::Inhalt;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

/// Begrenzter Hintergrund-Worker-Pool für Wellenformen, Transienten und Sampler-Übersichten.
/// Verhindert das gleichzeitige Erzeugen von Hunderten OS-Threads beim Öffnen großer Projekte.
const MAX_HINTERGRUND_THREADS: usize = 4;

struct HintergrundPool {
    zustand: Mutex<PoolZustand>,
    cv: Condvar,
}

struct PoolZustand {
    warteschlange: VecDeque<Box<dyn FnOnce() + Send + 'static>>,
    gestartet: usize,
}

pub(crate) fn im_hintergrund_rechnen(aufgabe: impl FnOnce() + Send + 'static) {
    static POOL: OnceLock<Arc<HintergrundPool>> = OnceLock::new();
    let pool = POOL.get_or_init(|| {
        Arc::new(HintergrundPool {
            zustand: Mutex::new(PoolZustand { warteschlange: VecDeque::new(), gestartet: 0 }),
            cv: Condvar::new(),
        })
    });
    let spawn_nr = {
        let mut g = pool.zustand.lock().unwrap_or_else(|e| e.into_inner());
        g.warteschlange.push_back(Box::new(aufgabe));
        if g.gestartet < MAX_HINTERGRUND_THREADS {
            g.gestartet += 1;
            Some(g.gestartet)
        } else {
            None
        }
    };
    if let Some(nr) = spawn_nr {
        let p = Arc::clone(pool);
        let _ = std::thread::Builder::new()
            .name(format!("osynth-wf-pool-{nr}"))
            .spawn(move || loop {
                let job = {
                    let mut g = p.zustand.lock().unwrap_or_else(|e| e.into_inner());
                    while g.warteschlange.is_empty() {
                        g = p.cv.wait(g).unwrap_or_else(|e| e.into_inner());
                    }
                    g.warteschlange.pop_front()
                };
                if let Some(f) = job {
                    f();
                }
            });
    }
    pool.cv.notify_one();
}

/// Frames pro Wert der feinsten Stufe; jede weitere Stufe fasst 4 zusammen.
pub const FEINSTE: u32 = 64;
const STUFEN: usize = 6;

#[derive(Debug)]
pub struct Stufe {
    pub frames_pro_wert: u32,
    pub min: Vec<f32>,
    pub max: Vec<f32>,
}

#[derive(Debug)]
pub struct Uebersicht {
    pub abtastrate: u32,
    pub frames: u64,
    pub stufen: Vec<Stufe>,
}

/// Baut die feinste Stufe Frame für Frame auf (ohne alle Frames zu halten).
struct Sammler {
    min: Vec<f32>,
    max: Vec<f32>,
    lo: f32,
    hi: f32,
    im_wert: u32,
    frames: u64,
}

impl Sammler {
    fn neu() -> Self {
        Sammler { min: Vec::new(), max: Vec::new(), lo: f32::MAX, hi: f32::MIN, im_wert: 0, frames: 0 }
    }
    fn frame(&mut self, lo: f32, hi: f32) {
        self.lo = self.lo.min(lo);
        self.hi = self.hi.max(hi);
        self.im_wert += 1;
        self.frames += 1;
        if self.im_wert == FEINSTE {
            self.abschliessen();
        }
    }
    fn abschliessen(&mut self) {
        if self.im_wert > 0 {
            self.min.push(self.lo);
            self.max.push(self.hi);
            self.lo = f32::MAX;
            self.hi = f32::MIN;
            self.im_wert = 0;
        }
    }
    fn fertig(mut self, abtastrate: u32) -> Uebersicht {
        self.abschliessen();
        let mut stufen = vec![Stufe { frames_pro_wert: FEINSTE, min: self.min, max: self.max }];
        for _ in 1..STUFEN {
            let l = stufen.last().unwrap();
            let min: Vec<f32> = l.min.chunks(4).map(|c| c.iter().copied().fold(f32::MAX, f32::min)).collect();
            let max: Vec<f32> = l.max.chunks(4).map(|c| c.iter().copied().fold(f32::MIN, f32::max)).collect();
            let f = l.frames_pro_wert * 4;
            stufen.push(Stufe { frames_pro_wert: f, min, max });
        }
        Uebersicht { abtastrate, frames: self.frames, stufen }
    }
}

impl Uebersicht {
    /// Übersicht aus Frames (Kanäle bereits zu Min/Max je Frame zusammengefasst).
    pub fn aus_frames(abtastrate: u32, lo: &[f32], hi: &[f32]) -> Uebersicht {
        let mut s = Sammler::neu();
        for (a, b) in lo.iter().zip(hi) {
            s.frame(*a, *b);
        }
        s.fertig(abtastrate)
    }

    pub fn dauer_s(&self) -> f64 {
        self.frames as f64 / self.abtastrate.max(1) as f64
    }

    /// Min/Max im Bereich [a, b) in Frames. Wählt die gröbste Stufe, die noch mindestens
    /// einen Wert pro Bereich hat.
    pub fn min_max(&self, a: f64, b: f64) -> Option<(f32, f32)> {
        if b <= 0.0 || a >= self.frames as f64 || b <= a {
            return None;
        }
        let breite = b - a;
        let stufe = self
            .stufen
            .iter()
            .rev()
            .find(|s| (s.frames_pro_wert as f64) <= breite)
            .unwrap_or(&self.stufen[0]);
        let f = stufe.frames_pro_wert as f64;
        let i0 = (a.max(0.0) / f).floor() as usize;
        let i1 = ((b / f).ceil() as usize).min(stufe.min.len()).max(i0 + 1).min(stufe.min.len());
        if i0 >= i1 {
            return None;
        }
        let lo = stufe.min[i0..i1].iter().copied().fold(f32::MAX, f32::min);
        let hi = stufe.max[i0..i1].iter().copied().fold(f32::MIN, f32::max);
        Some((lo, hi))
    }
}

/// Datei lesen und Übersicht bauen: WAV über `hound`, alles andere (FLAC, MP3, OGG,
/// AIFF) über `symphonia`, beides gestreamt.
pub fn berechnen(pfad: &Path) -> Result<Uebersicht, String> {
    let wav = pfad.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("wav") || e.eq_ignore_ascii_case("wave"));
    if wav && let Ok(u) = wav_lesen(pfad) {
        return Ok(u);
    }
    symphonia_lesen(pfad)
}

const MAX_AUDIO_SAMPLE_RATE: u32 = 768_000;
const MAX_AUDIO_CHANNELS: usize = 64;
const MAX_AUDIO_FRAMES: usize = 120_000_000;
const MAX_AUDIO_SAMPLES: usize = MAX_AUDIO_FRAMES * 2;

fn sample_puffer_bereiten<'a>(
    puf: &'a mut Option<symphonia::core::audio::SampleBuffer<f32>>,
    b: &symphonia::core::audio::AudioBufferRef<'_>,
    k: usize,
) -> Result<&'a mut symphonia::core::audio::SampleBuffer<f32>, String> {
    let spec = *b.spec();
    let benoetigte_frames = b.capacity().max(b.frames());
    if benoetigte_frames > MAX_AUDIO_FRAMES {
        return Err(format!("Audioblock überschreitet das Limit von {MAX_AUDIO_FRAMES} Frames"));
    }
    let benoetigte_samples = benoetigte_frames
        .checked_mul(k)
        .filter(|&n| n <= MAX_AUDIO_SAMPLES)
        .ok_or_else(|| "Audiopuffergröße überschreitet das Limit".to_string())?;
    if puf.as_ref().is_none_or(|sb| sb.capacity() < benoetigte_samples) {
        *puf = Some(symphonia::core::audio::SampleBuffer::<f32>::new(benoetigte_frames as u64, spec));
    }
    Ok(puf.as_mut().unwrap())
}

fn wav_lesen(pfad: &Path) -> Result<Uebersicht, String> {
    let mut r = hound::WavReader::open(pfad).map_err(|e| format!("{}: {e}", pfad.display()))?;
    let spec = r.spec();
    if spec.sample_rate == 0 || spec.sample_rate > MAX_AUDIO_SAMPLE_RATE {
        return Err(format!("{}: Abtastrate {} Hz außerhalb des gültigen Bereichs", pfad.display(), spec.sample_rate));
    }
    let k = spec.channels as usize;
    if k == 0 || k > MAX_AUDIO_CHANNELS {
        return Err(format!("{}: Kanalanzahl {k} außerhalb des gültigen Bereichs", pfad.display()));
    }
    let mut s = Sammler::neu();
    let (mut lo, mut hi, mut i) = (f32::MAX, f32::MIN, 0usize);
    let mut ablegen = |v: f32| -> Result<(), String> {
        lo = lo.min(v);
        hi = hi.max(v);
        i += 1;
        if i == k {
            if s.frames >= MAX_AUDIO_FRAMES as u64 {
                return Err(format!("{}: Datei überschreitet das Limit von {MAX_AUDIO_FRAMES} Frames", pfad.display()));
            }
            s.frame(lo, hi);
            lo = f32::MAX;
            hi = f32::MIN;
            i = 0;
        }
        Ok(())
    };
    match spec.sample_format {
        hound::SampleFormat::Float => {
            if spec.bits_per_sample != 32 {
                return Err(format!("{}: ungültige Gleitkomma-Bittiefe {} Bit", pfad.display(), spec.bits_per_sample));
            }
            for v in r.samples::<f32>() {
                ablegen(v.map_err(|e| e.to_string())?)?;
            }
        }
        hound::SampleFormat::Int => {
            if spec.bits_per_sample == 0 || spec.bits_per_sample > 32 {
                return Err(format!("{}: ungültige Bittiefe {} Bit", pfad.display(), spec.bits_per_sample));
            }
            let skala = 1.0 / (1u64 << (spec.bits_per_sample - 1)) as f32;
            for v in r.samples::<i32>() {
                ablegen(v.map_err(|e| e.to_string())? as f32 * skala)?;
            }
        }
    }
    Ok(s.fertig(spec.sample_rate))
}

fn symphonia_lesen(pfad: &Path) -> Result<Uebersicht, String> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
    use symphonia::core::errors::Error;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let datei = std::fs::File::open(pfad).map_err(|e| format!("{}: {e}", pfad.display()))?;
    let mss = MediaSourceStream::new(Box::new(datei), Default::default());
    let mut hint = Hint::new();
    if let Some(e) = pfad.extension().and_then(|e| e.to_str()) {
        hint.with_extension(e);
    }
    let probe = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|e| format!("{}: Format nicht erkannt ({e})", pfad.display()))?;
    let mut format = probe.format;
    let spur = format.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL).ok_or_else(|| format!("{}: keine Audiospur", pfad.display()))?;
    let spur_id = spur.id;
    if let Some(r) = spur.codec_params.sample_rate
        && (r == 0 || r > MAX_AUDIO_SAMPLE_RATE)
    {
        return Err(format!("{}: Abtastrate {r} Hz außerhalb des gültigen Bereichs", pfad.display()));
    }
    if let Some(c) = spur.codec_params.channels
        && (c.count() == 0 || c.count() > MAX_AUDIO_CHANNELS)
    {
        return Err(format!("{}: Kanalanzahl {} außerhalb des gültigen Bereichs", pfad.display(), c.count()));
    }
    if let Some(n) = spur.codec_params.n_frames
        && n > MAX_AUDIO_FRAMES as u64
    {
        return Err(format!("{}: Datei überschreitet das Limit von {MAX_AUDIO_FRAMES} Frames", pfad.display()));
    }
    let mut rate = spur.codec_params.sample_rate.unwrap_or(48000);
    let mut dec = symphonia::default::get_codecs().make(&spur.codec_params, &DecoderOptions::default()).map_err(|e| format!("{}: Codec ({e})", pfad.display()))?;
    let mut s = Sammler::neu();
    let mut puf: Option<SampleBuffer<f32>> = None;
    loop {
        let paket = match format.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(Error::ResetRequired) => break,
            Err(e) => return Err(format!("{}: {e}", pfad.display())),
        };
        if paket.track_id() != spur_id {
            continue;
        }
        match dec.decode(&paket) {
            Ok(b) => {
                let spec = *b.spec();
                if spec.rate == 0 || spec.rate > MAX_AUDIO_SAMPLE_RATE {
                    return Err(format!("{}: Abtastrate {} Hz außerhalb des gültigen Bereichs", pfad.display(), spec.rate));
                }
                let k = spec.channels.count();
                if k == 0 || k > MAX_AUDIO_CHANNELS {
                    return Err(format!("{}: Kanalanzahl {k} außerhalb des gültigen Bereichs", pfad.display()));
                }
                rate = spec.rate;
                if b.frames() == 0 {
                    continue;
                }
                if s.frames.saturating_add(b.frames() as u64) > MAX_AUDIO_FRAMES as u64 {
                    return Err(format!("{}: Datei überschreitet das Limit von {MAX_AUDIO_FRAMES} Frames", pfad.display()));
                }
                let sb = sample_puffer_bereiten(&mut puf, &b, k).map_err(|e| format!("{}: {e}", pfad.display()))?;
                sb.copy_interleaved_ref(b);
                for frame in sb.samples().chunks_exact(k) {
                    let (lo, hi) = frame.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
                    s.frame(lo, hi);
                }
            }
            Err(Error::DecodeError(_)) => continue,
            Err(e) => return Err(format!("{}: {e}", pfad.display())),
        }
    }
    if s.frames == 0 {
        return Err(format!("{}: keine Samples", pfad.display()));
    }
    Ok(s.fertig(rate))
}

enum Eintrag {
    Laedt,
    Fertig(Arc<Uebersicht>),
    Fehler(String),
}

/// Zwischenspeicher aller Übersichten, nach Sample-Inhalt.
pub struct Wellenformen {
    eintraege: HashMap<Inhalt, Eintrag>,
    tx: Sender<(Inhalt, Result<Uebersicht, String>)>,
    rx: Receiver<(Inhalt, Result<Uebersicht, String>)>,
}

impl Default for Wellenformen {
    fn default() -> Self {
        let (tx, rx) = channel();
        Wellenformen { eintraege: HashMap::new(), tx, rx }
    }
}

impl Wellenformen {
    /// Fertige Ergebnisse übernehmen. Liefert true, wenn neue da sind (neu zeichnen).
    pub fn abholen(&mut self) -> bool {
        let mut neu = false;
        while let Ok((inhalt, r)) = self.rx.try_recv() {
            neu = true;
            self.eintraege.insert(
                inhalt,
                match r {
                    Ok(u) => Eintrag::Fertig(Arc::new(u)),
                    Err(e) => Eintrag::Fehler(e),
                },
            );
        }
        neu
    }

    /// Übersicht holen; fehlt sie, wird sie im Hintergrund berechnet.
    pub fn holen(&mut self, inhalt: &Inhalt, pfad: impl FnOnce() -> PathBuf, ctx: &eframe::egui::Context) -> Option<Arc<Uebersicht>> {
        match self.eintraege.get(inhalt) {
            Some(Eintrag::Fertig(u)) => Some(u.clone()),
            Some(Eintrag::Laedt) | Some(Eintrag::Fehler(_)) => None,
            None => {
                self.eintraege.insert(inhalt.clone(), Eintrag::Laedt);
                let tx = self.tx.clone();
                let pfad = pfad();
                let inhalt = inhalt.clone();
                let ctx = ctx.clone();
                im_hintergrund_rechnen(move || {
                    let r = berechnen(&pfad);
                    let _ = tx.send((inhalt, r));
                    ctx.request_repaint();
                });
                None
            }
        }
    }

    /// Fertige Übersicht direkt eintragen (z. B. gleich nach dem Import).
    pub fn eintragen(&mut self, inhalt: Inhalt, u: Uebersicht) {
        self.eintraege.insert(inhalt, Eintrag::Fertig(Arc::new(u)));
    }

    pub fn fehler(&self, inhalt: &Inhalt) -> Option<&str> {
        match self.eintraege.get(inhalt) {
            Some(Eintrag::Fehler(e)) => Some(e),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stufen_und_bereich() {
        let n = 100_000;
        let lo: Vec<f32> = (0..n).map(|i| if i == 50_000 { -0.9 } else { -0.1 }).collect();
        let hi: Vec<f32> = (0..n).map(|i| if i == 70_000 { 0.8 } else { 0.1 }).collect();
        let u = Uebersicht::aus_frames(48000, &lo, &hi);
        assert_eq!(u.stufen.len(), STUFEN);
        assert_eq!(u.stufen[1].frames_pro_wert, 256);
        assert_eq!(u.min_max(0.0, n as f64), Some((-0.9, 0.8)));
        assert_eq!(u.min_max(0.0, 1000.0), Some((-0.1, 0.1)));
        // Spitze bleibt in jeder Stufe sichtbar
        let (a, _) = u.min_max(49_000.0, 51_000.0).unwrap();
        assert_eq!(a, -0.9);
        assert_eq!(u.min_max(n as f64, n as f64 + 10.0), None);
        assert!((u.dauer_s() - n as f64 / 48000.0).abs() < 1e-12);
    }

    #[test]
    fn wav_lesen() {
        let dir = std::env::temp_dir().join(format!("osynth-wf-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pfad = dir.join("t.wav");
        let spec = hound::WavSpec { channels: 2, sample_rate: 44100, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(&pfad, spec).unwrap();
        for i in 0..4410 {
            w.write_sample(if i == 100 { i16::MAX } else { 0i16 }).unwrap();
            w.write_sample(0i16).unwrap();
        }
        w.finalize().unwrap();
        let u = berechnen(&pfad).unwrap();
        assert_eq!(u.frames, 4410);
        // derselbe Inhalt über symphonia
        let v = symphonia_lesen(&pfad).unwrap();
        assert_eq!(v.frames, 4410);
        assert!(v.min_max(0.0, 4410.0).unwrap().1 > 0.99);
        let (_, hi) = u.min_max(0.0, 4410.0).unwrap();
        assert!(hi > 0.99);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn sample_puffer_waechst_bei_stereo_blockgroessenwechsel() {
        use symphonia::core::audio::{AudioBuffer, AudioBufferRef, Channels, Signal, SignalSpec};
        let spec = SignalSpec::new(48_000, Channels::FRONT_LEFT | Channels::FRONT_RIGHT);
        let mut puf = None;

        let mut b1 = AudioBuffer::<f32>::new(1024, spec);
        b1.render_reserved(Some(1024));
        let r1 = AudioBufferRef::F32(std::borrow::Cow::Borrowed(&b1));
        let sb1 = sample_puffer_bereiten(&mut puf, &r1, 2).unwrap();
        assert_eq!(sb1.capacity(), 2048);
        sb1.copy_interleaved_ref(r1);

        let mut b2 = AudioBuffer::<f32>::new(2048, spec);
        b2.render_reserved(Some(2048));
        let r2 = AudioBufferRef::F32(std::borrow::Cow::Borrowed(&b2));
        let sb2 = sample_puffer_bereiten(&mut puf, &r2, 2).unwrap();
        assert!(sb2.capacity() >= 4096);
        sb2.copy_interleaved_ref(r2);
        assert_eq!(sb2.samples().len(), 4096);
    }
}
